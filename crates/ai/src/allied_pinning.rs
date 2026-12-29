//! Gene `allied_pinning` (Refs #3937, Round 1 Lane 3a): lightweight marginal 2–3 unit allied
//! second-front pinning and relief pass.
//!
//! Runs immediately after `raid_enemy_resources` in `military.rs::plan_military` (outside
//! `if raid == 0`), using only legal `PlayerView` facts (shared Alliance vision). Never claims the
//! exclusive `Operation` slot (`operation.rs`), never declares a new war, never touches
//! `allocation.protected_units`, `occupation_lock`, active campaign assault units, settler escorts,
//! or last home garrisons, and never cannibalizes our own active `Campaign` siege against `E`.
//!
//! Bit flags on `DecisionParams::allied_pinning` (`0..=3`):
//! - Bit 1 (`1`): Part A — marginal 2–3 unit allied-flank target generation (plus 1-unit mounted
//!   raid onto an unguarded `exposure == 0` strategic/improved tile).
//! - Bit 2 (`2`): Part B — safe threat-range engagement pricing on the actual next reachable step
//!   (`exposure_at(step) * 2 < u.hp`, `max_city_damage_at(u, step) * 2 < u.hp`, legal retreat step,
//!   and local force safety / ranged standoff) plus immediate flank retreat hysteresis when
//!   superior enemy force arrives or home defense calls.
//! - `3`: full coupled Part A + Part B.

use crate::military::DEFEND_RADIUS;
use crate::plan::PlanKind;
use crate::scripted::Planner;
use legatum_core::data;
use legatum_core::rules::movement::can_step;
use legatum_core::view::UnitView;
use legatum_core::{Hex, TeamId, UnitClass, UnitId, UnitKind};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum hex distance from an eligible free unit to an enemy flank target.
const PIN_MAX_DIST: i32 = 10;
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
    /// Hard-only post-raid pass (`allied_pinning`): lightweight 2–3 unit allied second-front
    /// pinning and safe flank retreat hysteresis.
    pub(crate) fn allied_second_front_pin(&mut self, army: &[&UnitView]) {
        if !self.hard_defense() {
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
            self.allied_pin_for_enemy(
                army,
                e_team,
                &ally_fronts,
                &home_danger_cities,
                safety_enabled,
            );
        }
    }

    /// True if we already have an active `Campaign` plan or active city siege against `enemy_team`.
    /// Probe A caught self-siege interference (`-435 dCDmg`) when marginal pins pulled trailing
    /// units off our own siege of `enemy_team`.
    fn has_active_campaign_against(&self, enemy_team: TeamId) -> bool {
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
    fn ally_visible_fronts(&self, ally_team: TeamId, e_team: TeamId) -> Vec<Hex> {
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

    /// Own cities currently needing defense (`threat > local_defense` or damaged under threat).
    fn allied_pin_home_danger_cities(&self) -> Vec<Hex> {
        self.ctx
            .own_cities
            .iter()
            .enumerate()
            .filter(|&(i, c)| {
                self.ctx.threat[i] > self.local_defense(c)
                    || (c.hp < c.max_hp && self.ctx.threat[i] > 0)
            })
            .map(|(_, c)| c.pos)
            .collect()
    }

    /// True if `u` is garrisoning one of our own cities that has a non-barbarian hostile unit
    /// within watch distance (5 hexes, or 6 for our capital).
    fn is_watched_home_garrison(&self, u: &UnitView) -> bool {
        self.ctx.own_cities.iter().any(|c| {
            c.pos == u.pos && {
                let watch = if c.is_capital { 6 } else { 5 };
                self.ctx.enemy_units.iter().any(|e| {
                    e.military && !e.owner.is_barbarian() && e.pos.distance(c.pos) <= watch
                })
            }
        })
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
    fn enemy_guards_near(&self, pos: Hex) -> usize {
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

    /// Own non-retreating combat units within 3 hexes of `pos`, counting `u` at `step` plus any
    /// squadmates whose planned `step` is within 3 hexes of `pos`.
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
                    && !self.is_watched_home_garrison(u)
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
    fn is_pin_step_safe(
        &self,
        u: &UnitView,
        step: Hex,
        target_hex: Hex,
        squad_steps: &[(UnitId, Hex)],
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
            let ours_near = self.ours_near_with_squad(step, u.id, step, squad_steps);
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
        p.difficulty = AiDifficulty::Hard;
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
    fn easy_normal_and_gene_off_do_nothing() {
        let view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();
        for (diff, gene) in [
            (AiDifficulty::Easy, 3),
            (AiDifficulty::Normal, 3),
            (AiDifficulty::Hard, 0),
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
        p.difficulty = AiDifficulty::Hard;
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
        p2.difficulty = AiDifficulty::Hard;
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
        p1.difficulty = AiDifficulty::Hard;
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
        p2.difficulty = AiDifficulty::Hard;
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
        p.difficulty = AiDifficulty::Hard;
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
        p.difficulty = AiDifficulty::Hard;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        // Any issued step must strictly preserve Part B's 2x exposure & city-damage margin.
        for uid in [UnitId(10), UnitId(11)] {
            if let Some(step) = moved_to(&p.orders, uid) {
                let u = view.units.iter().find(|u| u.id == uid).unwrap();
                assert!(p.exposure_at(step) * 2 < u.hp);
                assert!(p.max_city_damage_at(u, step) * 2 < u.hp);
            }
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
        p_ret.difficulty = AiDifficulty::Hard;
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
            AiDifficulty::Hard,
        );
        b1.decisions.allied_pinning = 3;
        let orders1 = b1.orders(&view);

        let saved = serde_json::to_value(b1.opponent_memory().unwrap()).unwrap();
        let mut b2 = crate::ScriptedBrain::with_difficulty(
            Faction::Switzerland,
            42,
            B_ME,
            AiDifficulty::Hard,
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
        p_close.difficulty = AiDifficulty::Hard;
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
        p_gen_only.difficulty = AiDifficulty::Hard;
        p_gen_only.decisions.allied_pinning = 1;
        let army_g = p_gen_only.ctx.own_units.clone();
        p_gen_only.allied_second_front_pin(&army_g);

        let mut p_coupled = crate::fixture::planner(&risk_view, 7);
        p_coupled.difficulty = AiDifficulty::Hard;
        p_coupled.decisions.allied_pinning = 3;
        let army_c = p_coupled.ctx.own_units.clone();
        p_coupled.allied_second_front_pin(&army_c);

        // Under coupled mode `3`, no unit may enter a tile violating the 2x safety margin.
        for uid in [UnitId(10), UnitId(11)] {
            if let Some(step) = moved_to(&p_coupled.orders, uid) {
                let u = risk_view.units.iter().find(|u| u.id == uid).unwrap();
                assert!(p_coupled.exposure_at(step) * 2 < u.hp);
            }
        }
        // Part A alone (`1`) does not enforce Part B's 2x margin or retreat-escape check.
        assert!(
            !p_gen_only.orders.is_empty(),
            "Part A alone should still generate pin moves"
        );
    }
}
