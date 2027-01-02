//! Reserve this turn's movement in tactical order, using only the fogged view.
//! Replan after each yield: a newly parked friend changes the engine's routes.

use crate::scripted::Planner;
#[cfg(test)]
use legatum_core::Terrain;
use legatum_core::path::{find_path, hop};
use legatum_core::rules::movement::can_step;
use legatum_core::state::Map;
use legatum_core::view::{PACKED_COAST, PACKED_COST_SHIFT, PACKED_ROAD};
use legatum_core::{Hex, Order, PlayerId, UnitId};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

const H_ANY: u8 = 1 << 0;
const H_MILITARY: u8 = 1 << 1;
const H_CITY: u8 = 1 << 2;
const H_NEUTRAL_BLOCKED: u8 = 1 << 3;

const R_PASSABLE: u8 = 1 << 0;
const R_LEAVING: u8 = 1 << 1;
const R_WAITING: u8 = 1 << 2;

/// Turn-invariant tables and reusable scratch buffers for `Planner::movement_conflict`.
struct ConflictCtx<'a> {
    friendly: BTreeMap<UnitId, &'a legatum_core::view::UnitView>,
    hostile_flags: Vec<u8>,
    declared: BTreeSet<legatum_core::TeamId>,
    open_by_owner: BTreeMap<PlayerId, Vec<bool>>,
    settler_blocked_by_owner: BTreeMap<PlayerId, Vec<bool>>,
    exits_by_owner: BTreeMap<PlayerId, Vec<i32>>,
    round_flags: [Vec<u8>; 2],
    round_flags_dirty: [Vec<usize>; 2],
}

impl<'a> ConflictCtx<'a> {
    fn new(planner: &'a Planner<'a>, map: &Map) -> Self {
        let view = planner.view();
        let friendly: BTreeMap<_, _> = view
            .units
            .iter()
            .filter(|u| {
                view.players
                    .iter()
                    .any(|p| p.id == u.owner && p.team == view.team)
                    || view.allied(view.me, u.owner)
            })
            .map(|u| (u.id, u))
            .collect();
        let mut hostile_flags = vec![0u8; map.len()];
        for u in &planner.ctx.enemy_units {
            if let Some(i) = map.index(u.pos) {
                hostile_flags[i] |= H_ANY;
                if u.military {
                    hostile_flags[i] |= H_MILITARY;
                }
            }
        }
        for c in &planner.ctx.enemy_cities {
            if let Some(i) = map.index(c.pos) {
                hostile_flags[i] |= H_CITY;
            }
        }
        let declared: BTreeSet<legatum_core::TeamId> = planner
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::DeclareWar {
                    against,
                    breach: false,
                } => Some(*against),
                _ => None,
            })
            .collect();
        // A surprise war declared in this submission makes that team's units hostile before
        // movement (G20): a snipe steps onto its Settler.
        let mut declared_at = vec![false; map.len()];
        if !declared.is_empty() {
            for u in view
                .units
                .iter()
                .filter(|u| declared.contains(&view.team_of(u.owner)))
            {
                if let Some(i) = map.index(u.pos) {
                    declared_at[i] = true;
                    hostile_flags[i] |= H_ANY;
                    if u.military {
                        hostile_flags[i] |= H_MILITARY;
                    }
                }
            }
        }
        for (i, (&neutral, &decl)) in planner
            .ctx
            .neutral_at
            .iter()
            .zip(declared_at.iter())
            .enumerate()
        {
            if neutral && !decl {
                hostile_flags[i] |= H_NEUTRAL_BLOCKED;
            }
        }

        Self {
            friendly,
            hostile_flags,
            declared,
            open_by_owner: BTreeMap::new(),
            settler_blocked_by_owner: BTreeMap::new(),
            exits_by_owner: BTreeMap::new(),
            round_flags: [vec![0u8; map.len()], vec![0u8; map.len()]],
            round_flags_dirty: [Vec::with_capacity(16), Vec::with_capacity(32)],
        }
    }

    fn ensure_open(&mut self, view: &legatum_core::view::PlayerView, owner: PlayerId) {
        self.open_by_owner.entry(owner).or_insert_with(|| {
            let declared = &self.declared;
            let entry = view.entry_table(owner, legatum_core::UnitKind::Scout);
            view.tiles
                .iter()
                .map(|t| {
                    entry.can_enter(view, t.owner)
                        || t.owner.is_some_and(|o| declared.contains(&view.team_of(o)))
                })
                .collect()
        });
    }

    fn ensure_exits(&mut self, view: &legatum_core::view::PlayerView, map: &Map, owner: PlayerId) {
        if !self.exits_by_owner.contains_key(&owner) {
            let open_at = &self.open_by_owner[&owner];
            let exits = view.exit_distances(map, |h| view.index(h).is_some_and(|i| open_at[i]));
            self.exits_by_owner.insert(owner, exits);
        }
    }

    fn ensure_settler_blocked(&mut self, view: &legatum_core::view::PlayerView, owner: PlayerId) {
        self.settler_blocked_by_owner
            .entry(owner)
            .or_insert_with(|| {
                let declared = &self.declared;
                view.tiles
                    .iter()
                    .map(|t| {
                        t.owner.is_some_and(|o| {
                            view.at_war(owner, o) || declared.contains(&view.team_of(o))
                        })
                    })
                    .collect()
            });
    }
}

impl Planner<'_> {
    /// Find the participant that would invalidate a proposed siege before committing
    /// the force. The caller removes it and forecasts the smaller force again.
    pub(crate) fn assault_traffic_conflict(
        &mut self,
        arrivals: &[(&legatum_core::view::UnitView, Hex)],
        target: Hex,
    ) -> Option<UnitId> {
        let mut movers = BTreeMap::new();
        let mut paths = BTreeMap::new();
        let mut priority = Vec::new();
        for order in &self.orders {
            match order {
                Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                    movers.insert(*unit, *to);
                    priority.push(*unit);
                    if let Order::MoveUnitPath { path, .. } = order {
                        paths.insert(*unit, path.clone());
                    }
                }
                _ => {}
            }
        }
        let attacks = self.assault_attacks.clone();
        let mut group = Vec::new();
        for &(unit, to) in arrivals {
            if to != unit.pos {
                movers.insert(unit.id, to);
                priority.push(unit.id);
                group.push(unit.id);
                if to == target {
                    self.assault_attacks.insert(unit.id);
                }
            }
        }
        priority.sort_by_key(|id| {
            let u = self
                .ctx
                .own_units
                .iter()
                .find(|u| u.id == *id)
                .expect("own mover");
            if self.retreats.contains(id) {
                (false, u.hp, Reverse(self.unit_exposure_key(u, u.pos).0))
            } else {
                (true, 0, Reverse(0))
            }
        });
        self.assault_groups.push(group);
        let view = self.view();
        let map = view.tiles.terrain_map(view.width, view.height);
        let mut conflict_ctx = ConflictCtx::new(self, map);
        let conflict = self.movement_conflict(map, &mut conflict_ctx, &movers, &paths, &priority);
        self.assault_groups.pop();
        self.assault_attacks = attacks;
        conflict
    }

    pub fn dedupe_first_steps(&mut self) {
        let mut movers: BTreeMap<UnitId, Hex> = self
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                    Some((*unit, *to))
                }
                _ => None,
            })
            .collect();
        if movers.is_empty() {
            return;
        }
        let mut paths: BTreeMap<_, _> = self
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnitPath { unit, path, .. } => Some((*unit, path.clone())),
                _ => None,
            })
            .collect();
        let mut priority: Vec<_> = self
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. } => {
                    self.ctx.own_units.iter().find(|u| u.id == *unit)
                }
                _ => None,
            })
            .copied()
            .collect();
        // Stable sorting retains the planner's phase order for equally urgent moves.
        // Unit IDs can break tactical ties, but cannot put a routine march before an escape.
        priority.sort_by_key(|u| {
            if self.retreats.contains(&u.id) {
                (false, u.hp, Reverse(self.unit_exposure_key(u, u.pos).0))
            } else {
                (true, 0, Reverse(0))
            }
        });
        let priority: Vec<_> = priority.into_iter().map(|u| u.id).collect();
        let view = self.view();
        let map = view.tiles.terrain_map(view.width, view.height);
        let mut conflict_ctx = ConflictCtx::new(self, map);
        let mut tried: BTreeSet<_> = movers.iter().map(|(&id, &to)| (id, to)).collect();
        while let Some(id) =
            self.movement_conflict(map, &mut conflict_ctx, &movers, &paths, &priority)
        {
            let u = self.ctx.own_units.iter().find(|u| u.id == id).unwrap();
            // A yield can close the chosen route. Try other known, safer arrivals before
            // parking an escape. Every attempt is new, and every other failure removes a
            // mover, so this reconciliation terminates even in an enclosed traffic jam.
            let mut alternatives: Vec<_> = if self.retreats.contains(&id) {
                u.pos
                    .within_iter(u.max_moves.max(1))
                    .filter(|h| {
                        !tried.contains(&(id, *h))
                            && self.ctx.reachable(u.pos, *h)
                            && self.unit_exposure_key(u, *h) < self.unit_exposure_key(u, u.pos)
                            && view
                                .index(*h)
                                .is_some_and(|i| !self.ctx.hostile_at[i] && !self.ctx.neutral_at[i])
                            && !view
                                .units
                                .iter()
                                .any(|other| other.pos == *h && other.military == u.military)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            alternatives.sort_by_key(|h| self.recovery_key(u, *h));
            if let Some(&to) = alternatives.first() {
                tried.insert((id, to));
                if u.kind == legatum_core::UnitKind::Settler {
                    let declared = &conflict_ctx.declared;
                    let route = find_path(map, u.pos, to, |h| {
                        let base = view.tile_move_cost_for(u.owner, h);
                        base.filter(|_| {
                            view.index(h).is_some_and(|i| {
                                view.tile(h).is_some_and(|tile| {
                                    view.passage_allowed(u.owner, u.kind, tile.owner)
                                        && !tile.owner.is_some_and(|owner| {
                                            view.at_war(u.owner, owner)
                                                || declared.contains(&view.team_of(owner))
                                        })
                                }) && !self.ctx.hostile_at[i]
                                    && !self.ctx.neutral_at[i]
                            })
                        })
                    });
                    if let Some(route) = route {
                        movers.insert(id, to);
                        paths.insert(id, route);
                    } else {
                        movers.remove(&id);
                        paths.remove(&id);
                    }
                } else {
                    movers.insert(id, to);
                    paths.remove(&id);
                }
            } else {
                movers.remove(&id);
            }
            for group in &self.assault_groups {
                if group.iter().any(|id| !movers.contains_key(id)) {
                    for id in group {
                        movers.remove(id);
                    }
                }
            }
        }
        for o in &mut self.orders {
            if let Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } = o {
                if let Some(&target) = movers.get(unit) {
                    *to = target;
                    if let Some(path) = paths.get(unit) {
                        match o {
                            Order::MoveUnitPath { path: current, .. } => *current = path.clone(),
                            Order::MoveUnit { unit, .. } => {
                                *o = Order::MoveUnitPath {
                                    unit: *unit,
                                    to: target,
                                    path: path.clone(),
                                    stop_on_block: true,
                                }
                            }
                            _ => unreachable!(),
                        }
                    } else {
                        *o = Order::MoveUnit {
                            unit: *unit,
                            to: target,
                        };
                    }
                } else {
                    *o = Order::SkipUnit { unit: *unit };
                }
            }
        }
    }

    /// Predict friendly occupancy one movement round at a time. The engine repaths each
    /// round as units arrive or exhaust their budget; a single start-of-turn path is stale.
    /// Return the lower-priority mover in a conflict. Stationary occupants cannot yield.
    fn movement_conflict(
        &self,
        map: &Map,
        ctx: &mut ConflictCtx<'_>,
        movers: &BTreeMap<UnitId, Hex>,
        paths: &BTreeMap<UnitId, Vec<Hex>>,
        priority: &[UnitId],
    ) -> Option<UnitId> {
        let view = self.view();
        let rank: BTreeMap<_, _> = priority
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, i))
            .collect();
        let mut positions: BTreeMap<_, _> =
            ctx.friendly.iter().map(|(&id, u)| (id, u.pos)).collect();
        let railways = view
            .research
            .known
            .contains(&legatum_core::TechId::Railways);
        let bonus = |owner, pos| {
            view.tile(pos).map_or(0, |t| {
                legatum_core::data::turn_start_bonus(
                    t.road != 0,
                    t.terrain
                        .is_some_and(|terrain| view.rule_experiments.embarked_on(terrain)),
                    owner == view.me && railways,
                )
            })
        };
        let mut budgets: BTreeMap<_, _> = ctx
            .friendly
            .iter()
            .map(|(&id, u)| (id, u.max_moves + bonus(u.owner, u.pos)))
            .collect();
        let rounds = budgets.values().copied().max().unwrap_or(0);
        let mut attacked = BTreeSet::new();
        // Melee attacks sure to clear their tile (core `movement::sure_to_clear`, issue 892): the
        // attacker advances, so its tile is a free one for the friends behind it.
        let clears: BTreeSet<UnitId> = movers
            .iter()
            .filter(|&(id, goto)| {
                ctx.friendly.get(id).is_some_and(|u| {
                    u.military
                        && legatum_core::data::attacks_in_melee(u.kind)
                        && u.pos.distance(*goto) == 1
                        && view.tile_move_cost_for(u.owner, *goto).is_some()
                        && !view.cities.iter().any(|c| c.pos == *goto && c.hp > 0)
                        && map
                            .index(*goto)
                            .is_some_and(|gi| (ctx.hostile_flags[gi] & H_MILITARY) != 0)
                        && legatum_core::forecast::forecast_attack_mode(
                            view,
                            *id,
                            *goto,
                            legatum_core::forecast::AttackMode::Melee,
                        )
                        .is_some_and(|f| !f.ranged && f.win_chance == 100 && f.loss_chance == 0)
                })
            })
            .map(|(&id, _)| id)
            .collect();
        // A round in which a mover waited its turn (below) adds a round: the waiter still has
        // its moves, and the resolver goes on while anyone advances.
        let mut waits = 0;
        let mut active: Vec<UnitId> = Vec::new();
        for round in 0..rounds * 2 {
            if round >= rounds + waits {
                break;
            }
            active.clear();
            for (&id, &to) in movers {
                if positions[&id] != to && budgets[&id] > 0 {
                    active.push(id);
                }
            }
            if active.is_empty() {
                break;
            }
            for m in 0..2 {
                for idx in ctx.round_flags_dirty[m].drain(..) {
                    ctx.round_flags[m][idx] = 0;
                }
            }
            // Classify every friendly unit into packed per-class tile bitflags for this round.
            for (&id, u) in &ctx.friendly {
                let pos = positions[&id];
                let Some(pi) = map.index(pos) else {
                    continue;
                };
                let m = usize::from(u.military);
                let is_active = movers.get(&id).is_some_and(|&to| pos != to) && budgets[&id] > 0;
                let bits = if !is_active {
                    R_PASSABLE
                        | if movers.get(&id).is_some_and(|&goto| goto != pos) {
                            R_WAITING
                        } else {
                            0
                        }
                } else {
                    let goto = movers[&id];
                    let staying = pos.distance(goto) == 1
                        && map.index(goto).is_some_and(|gi| {
                            let hf = ctx.hostile_flags[gi];
                            (hf & (H_CITY | H_MILITARY)) != 0 || (!u.military && (hf & H_ANY) != 0)
                        });
                    if staying && clears.contains(&id) {
                        // A free tile: the attacker advances out of it this round.
                        0
                    } else if staying {
                        R_PASSABLE
                    } else {
                        R_LEAVING
                    }
                };
                if bits != 0 {
                    if ctx.round_flags[m][pi] == 0 {
                        ctx.round_flags_dirty[m].push(pi);
                    }
                    ctx.round_flags[m][pi] |= bits;
                }
            }
            let mut next = positions.clone();
            let budgets_before = budgets.clone();
            let mut reservations: BTreeMap<(PlayerId, bool), BTreeMap<Hex, bool>> = BTreeMap::new();
            // The resolver declares claims in unit-id order. Tactical priority only decides
            // which order to drop if a conflict cannot be reconciled.
            for &id in &active {
                let u = ctx.friendly[&id];
                let pos = positions[&id];
                let Some(pos_idx) = map.index(pos) else {
                    return Some(id);
                };
                let goto = movers[&id];
                let m = usize::from(u.military);
                let is_settler = u.kind == legatum_core::UnitKind::Settler;
                ctx.ensure_open(view, u.owner);
                let in_closed = !ctx.open_by_owner[&u.owner][pos_idx];
                if in_closed {
                    ctx.ensure_exits(view, map, u.owner);
                }
                if is_settler {
                    ctx.ensure_settler_blocked(view, u.owner);
                }
                let open_at = ctx.open_by_owner[&u.owner].as_slice();
                let exits_ref = in_closed.then(|| ctx.exits_by_owner[&u.owner].as_slice());
                let settler_blocked =
                    is_settler.then(|| ctx.settler_blocked_by_owner[&u.owner].as_slice());
                let hostile_flags = ctx.hostile_flags.as_slice();
                let round_flags = ctx.round_flags[m].as_slice();

                // Extract 6-neighbor reservations once per unit so A* never touches BTreeMap.
                let mut hard_buf = [usize::MAX; 6];
                let mut hard_len = 0usize;
                let mut soft_buf = [usize::MAX; 6];
                let mut soft_len = 0usize;
                if let Some(steps) = reservations.get(&(u.owner, u.military)) {
                    for nb in pos.neighbors() {
                        if let Some(&pass_through) = steps.get(&nb)
                            && let Some(ni) = map.index(nb)
                        {
                            if pass_through {
                                soft_buf[soft_len] = ni;
                                soft_len += 1;
                            } else {
                                hard_buf[hard_len] = ni;
                                hard_len += 1;
                            }
                        }
                    }
                }
                let reserved_hard = &hard_buf[..hard_len];
                let reserved_soft = &soft_buf[..soft_len];

                let avoid_mask = if u.military {
                    H_CITY | H_MILITARY
                } else {
                    H_CITY | H_MILITARY | H_ANY
                };
                // Answers for the goal too: a crossing cannot land on a hostile goal. The
                // route searches exempt the goal themselves.
                let avoid =
                    |i: usize| (hostile_flags[i] & avoid_mask) != 0 || reserved_hard.contains(&i);
                // Friends that stay this round are crossed, never ended on (`path::hop`).
                let passable = |i: usize| (round_flags[i] & R_PASSABLE) != 0;
                let waiting = |i: usize| (round_flags[i] & R_WAITING) != 0;
                let risky = |i: usize| i != pos_idx && (round_flags[i] & R_LEAVING) != 0;
                let reserved = |i: usize| reserved_soft.contains(&i);
                let can_embark = view.can_embark_coast(u.owner);
                // Use the resolver's attack-only endpoint without opening intermediate peaks.
                let (route_tiles, _) = view.packed_route_tiles(u.owner, u.kind, goto);
                let packed = route_tiles.as_ref();
                struct ConflictCost<'a> {
                    packed: &'a [u16],
                    hostile_flags: &'a [u8],
                    settler_blocked: Option<&'a [bool]>,
                    open_at: &'a [bool],
                    exits_ref: Option<&'a [i32]>,
                    can_embark: bool,
                }
                impl legatum_core::path::IndexedCost for ConflictCost<'_> {
                    #[inline(always)]
                    fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
                        if (self.hostile_flags[bi] & H_NEUTRAL_BLOCKED) != 0 {
                            return None;
                        }
                        if self.settler_blocked.is_some_and(|sb| sb[bi]) {
                            return None;
                        }
                        let border_ok = self.open_at[bi]
                            || (!self.open_at[ai] && self.exits_ref.is_some_and(|d| d[bi] < d[ai]));
                        if !border_ok {
                            return None;
                        }
                        let bi_info = self.packed[bi];
                        if self.can_embark && (bi_info & PACKED_COAST) != 0 {
                            return Some(1);
                        }
                        let base = (bi_info >> PACKED_COST_SHIFT) as i32;
                        if base == 0 {
                            return None;
                        }
                        let ai_info = self.packed[ai];
                        if (ai_info & PACKED_COAST) != 0 {
                            return Some(1);
                        }
                        let road = (ai_info & PACKED_ROAD) != 0 && (bi_info & PACKED_ROAD) != 0;
                        let river = i32::from(!road && (ai_info & (1u16 << dir)) != 0);
                        Some(base + river)
                    }
                }
                let step_cost_dir = |ai: usize, bi: usize, dir: usize| -> Option<i32> {
                    let bi_info = packed[bi];
                    if can_embark && (bi_info & PACKED_COAST) != 0 {
                        return Some(1);
                    }
                    let base = (bi_info >> PACKED_COST_SHIFT) as i32;
                    if base == 0 {
                        return None;
                    }
                    let ai_info = packed[ai];
                    if (ai_info & PACKED_COAST) != 0 {
                        return Some(1);
                    }
                    let road = (ai_info & PACKED_ROAD) != 0 && (bi_info & PACKED_ROAD) != 0;
                    let river = i32::from(!road && (ai_info & (1u16 << dir)) != 0);
                    Some(base + river)
                };
                let step_cost_hex = |a: Hex, b: Hex| -> Option<i32> {
                    let dir = a.direction_to(b)?;
                    map.index(a)
                        .zip(map.index(b))
                        .and_then(|(ai, bi)| step_cost_dir(ai, bi, dir))
                };
                let edge_cost = ConflictCost {
                    packed,
                    hostile_flags,
                    settler_blocked,
                    open_at,
                    exits_ref,
                    can_embark,
                };
                use legatum_core::path::IndexedCost;
                enum ConflictRoute {
                    Single(Hex),
                    Multi(Vec<Hex>),
                }
                impl ConflictRoute {
                    #[inline]
                    fn first(&self) -> Option<Hex> {
                        match self {
                            Self::Single(h) => Some(*h),
                            Self::Multi(v) => v.first().copied(),
                        }
                    }
                    #[inline]
                    fn multi(&self) -> Option<&[Hex]> {
                        match self {
                            Self::Single(_) => None,
                            Self::Multi(v) if v.len() > 1 => Some(v.as_slice()),
                            Self::Multi(_) => None,
                        }
                    }
                }
                let route = if let Some(path) = paths.get(&id) {
                    // Confirmed routes do not repath around parked units. Match the
                    // resolver's cursor, including a mover that waited a round.
                    let cursor = path.iter().position(|h| *h == pos).map_or(0, |i| i + 1);
                    let rest = &path[cursor.min(path.len())..];
                    let step = rest.first().copied().filter(|h| {
                        pos.direction_to(*h).is_some_and(|dir| {
                            map.index(*h)
                                .is_some_and(|hi| edge_cost.edge_cost(pos_idx, hi, dir).is_some())
                        })
                    });
                    // A confirmed step into a friend that stays crosses it when the rest of
                    // the route lands (the resolver's `next_step`).
                    step.map(|s| {
                        if rest.len() > 1 && s != goto && map.index(s).is_some_and(passable) {
                            ConflictRoute::Multi(rest.to_vec())
                        } else {
                            ConflictRoute::Single(s)
                        }
                    })
                } else if let Some(dir) = pos.direction_to(goto)
                    && let Some(goto_idx) = map.index(goto)
                    && match edge_cost.edge_cost(pos_idx, goto_idx, dir) {
                        Some(1) => true,
                        Some(2) => {
                            let ai_info = packed[pos_idx];
                            let bi_info = packed[goto_idx];
                            let road = (ai_info & PACKED_ROAD) != 0 && (bi_info & PACKED_ROAD) != 0;
                            let has_river = !road && (ai_info & (1u16 << dir)) != 0;
                            !has_river
                        }
                        _ => false,
                    }
                {
                    // Same exact 1-cost / river-free 2-cost rough adjacent fast-path as `rules::movement::next_step`.
                    Some(ConflictRoute::Single(goto))
                } else {
                    // The resolver's costing (`rules::movement::next_step`).
                    legatum_core::path::route_around_friends_on_grid_scaled_dir_cost(
                        map.width,
                        map.height,
                        map.has_roads(),
                        u.owner == view.me && railways,
                        pos,
                        goto,
                        &edge_cost,
                        |bi| {
                            let info = packed[bi];
                            ((info & PACKED_ROAD) != 0, (info & PACKED_COAST) != 0)
                        },
                        avoid,
                        passable,
                        waiting,
                        risky,
                        (budgets[&id], u.max_moves),
                        reserved,
                    )
                    .map(ConflictRoute::Multi)
                };
                let Some(route) = route else {
                    return Some(id);
                };
                let mut step = route.first().expect("non-empty route");
                let mut step_cost = step_cost_hex(pos, step).expect("path is passable");
                // The resolver's hop across friends that stay: it lands beyond them when it
                // can pay for the crossing, waits a turn when it cannot, and otherwise steps
                // into the friend (a conflict below).
                if step != goto
                    && let Some(route) = route.multi()
                    && let Some((landing, total)) = hop(route, pos, step_cost_hex, |h| {
                        map.index(h).is_some_and(passable)
                    })
                {
                    let li = view.index(landing).expect("on map");
                    let foe =
                        (hostile_flags[li] & (H_ANY | H_CITY)) != 0 || self.ctx.neutral_at[li];
                    if !foe && total <= budgets[&id] {
                        step = landing;
                        step_cost = total;
                    } else if !foe && total <= u.max_moves + bonus(u.owner, pos) {
                        budgets.insert(id, 0);
                        continue;
                    }
                }
                if !can_step(budgets[&id], u.max_moves, step_cost) {
                    budgets.insert(id, 0);
                    continue;
                }
                let attacks_from_next = step.distance(goto) == 1
                    && map.index(goto).is_some_and(|gi| {
                        let hf = hostile_flags[gi];
                        (hf & (H_CITY | H_MILITARY)) != 0 || (!u.military && (hf & H_ANY) != 0)
                    });
                reservations
                    .entry((u.owner, u.military))
                    .or_default()
                    .entry(step)
                    .or_insert(
                        step != goto && budgets_before[&id] > step_cost && !attacks_from_next,
                    );
                let step_hf = map.index(step).map_or(0, |si| hostile_flags[si]);
                if (step_hf & (H_ANY | H_CITY)) != 0 {
                    // Do not invent combat outcomes. A favorable attack may be coordinated
                    // with other attackers, but followers cannot rely on the attacker leaving.
                    if !u.military
                        || ((step_hf & (H_MILITARY | H_CITY)) != 0
                            && self.too_risky(u, step)
                            && !self.assault_attacks.contains(&id))
                    {
                        return Some(id);
                    }
                    budgets.insert(id, 0);
                    if step == goto {
                        attacked.insert(id);
                        if clears.contains(&id) {
                            next.insert(id, step);
                        }
                    }
                    continue;
                }
                next.insert(id, step);
                budgets.insert(id, (budgets[&id] - step_cost).max(0));
            }
            // Holds, exhausted movers and combatants occupy their tile before any incoming
            // claims. Friendly chains and swaps remain possible when every link can leave.
            // Two movers that claim one tile in the same round take turns the way the resolver
            // has them (`rules::movement`, step 5: claimants that share an owner advance by
            // unit id): the lower id advances and the other waits this round with its moves
            // intact. A mover that waits holds its tile, so a mover entering that tile waits
            // too. Neither is a conflict: the resolver does the same and both still arrive.
            let mut waiting_now: BTreeSet<UnitId> = BTreeSet::new();
            loop {
                let mut claimed: BTreeMap<_, _> = ctx
                    .friendly
                    .iter()
                    .filter(|(id, _)| positions[id] == next[id])
                    .map(|(&id, u)| ((u.military, next[&id]), id))
                    .collect();
                let mut clash = None;
                for &id in priority {
                    if positions[&id] != next[&id]
                        && let Some(other) =
                            claimed.insert((ctx.friendly[&id].military, next[&id]), id)
                    {
                        clash = Some((id, other));
                        break;
                    }
                }
                let Some((id, other)) = clash else {
                    break;
                };
                let loser = if positions[&other] != next[&other] {
                    // Both arrive this round.
                    id.max(other)
                } else if waiting_now.contains(&other) {
                    // The occupant is a mover that waits this round: the chain behind it waits.
                    id
                } else {
                    // A lower-priority mover that arrived earlier can still yield its
                    // whole turn. An originally parked occupant cannot be displaced.
                    return Some(if movers.contains_key(&other) && rank[&other] > rank[&id] {
                        other
                    } else {
                        id
                    });
                };
                next.insert(loser, positions[&loser]);
                if !attacked.contains(&loser) {
                    // A melee attacker that loses the advance tie has already spent its
                    // turn in combat and stays put; it does not wait to retry next round.
                    budgets.insert(loser, budgets_before[&loser]);
                    waiting_now.insert(loser);
                }
            }
            if !waiting_now.is_empty() {
                waits += 1;
            }
            positions = next;
        }
        // A newly parked unit can lengthen an escape without directly colliding. Check the
        // actual arrival this turn, not just the safety of the order's distant destination.
        priority.iter().copied().find(|id| {
            movers.contains_key(id)
                && ((self.retreats.contains(id)
                    && self.unit_exposure_key(ctx.friendly[id], positions[id])
                        >= self.unit_exposure_key(ctx.friendly[id], ctx.friendly[id].pos))
                    || (self.assault_groups.iter().any(|group| group.contains(id))
                        && positions[id] != movers[id]
                        && !attacked.contains(id)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::{Faction, PlayerView, UnitKind};

    fn corridor() -> PlayerView {
        let mut builder = ViewBuilder::new(12, 7).unit(1, ME, UnitKind::Spearman, off(3, 3));
        for row in 0..7 {
            for col in 0..12 {
                builder = builder.terrain(
                    off(col, row),
                    if row == 3 && (3..=8).contains(&col) {
                        Terrain::Grassland
                    } else {
                        Terrain::Ocean
                    },
                );
            }
        }
        let mut view = builder.build();
        view.diplomacy.legacy = false; // Missing foreign relations are Peace in this view.
        view
    }

    #[test]
    fn preflight_accepts_the_same_reserved_pass_as_core_and_preview() {
        let mut builder = ViewBuilder::new(12, 10)
            .unit(1, ME, UnitKind::Spearman, off(4, 3))
            .unit(2, ME, UnitKind::Spearman, off(4, 4));
        for row in 0..10 {
            for col in 0..12 {
                let open = (1..=10).contains(&col) && (row == 4 || row == 8)
                    || (5..=7).contains(&row) && (col == 1 || col == 10)
                    || (col, row) == (4, 3);
                builder = builder.terrain(
                    off(col, row),
                    if open {
                        Terrain::Grassland
                    } else {
                        Terrain::Ocean
                    },
                );
            }
        }
        let mut view = builder.build();
        view.diplomacy.legacy = false;
        let planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        let movers = BTreeMap::from([(UnitId(1), off(9, 4)), (UnitId(2), off(8, 4))]);
        let map = view.tiles.terrain_map(view.width, view.height);
        let mut conflict_ctx = ConflictCtx::new(&planner, map);
        assert_eq!(
            planner.movement_conflict(
                map,
                &mut conflict_ctx,
                &movers,
                &BTreeMap::new(),
                &[UnitId(1), UnitId(2)]
            ),
            None
        );
    }

    fn reserve(view: &PlayerView) -> Vec<Order> {
        reserve_to(view, off(7, 3))
    }

    fn reserve_to(view: &PlayerView, to: Hex) -> Vec<Order> {
        let mut planner = Planner::new(
            view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        planner.orders.push(Order::MoveUnit {
            unit: UnitId(1),
            to,
        });
        planner.dedupe_first_steps();
        planner.orders
    }

    #[test]
    fn settler_retreat_reconciliation_keeps_the_alternative_out_of_enemy_territory() {
        let start = Hex::new(7, 8);
        let mut view = ViewBuilder::new(26, 18)
            .city(9, ENEMY, Hex::new(10, 8), 3)
            .unit(1, ME, UnitKind::Settler, start)
            .unit(50, ENEMY, UnitKind::Scout, Hex::new(5, 8))
            .build();
        for i in 0..view.tiles.len() {
            let h = Hex::from_offset(i as i32 % view.width, i as i32 / view.width);
            view.tiles[i].terrain = Some(if h.r == 8 && (5..=10).contains(&h.q) {
                Terrain::Grassland
            } else {
                Terrain::Ocean
            });
        }
        for blocked_route in [false, true] {
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            p.plan_settlers();
            assert_eq!(p.orders, [Order::SkipUnit { unit: UnitId(1) }]);
            assert!(p.retreats.contains(&UnitId(1)));
            if blocked_route {
                // A stale confirmed route cannot replace the settler's safe hold decision.
                p.orders[0] = Order::MoveUnitPath {
                    unit: UnitId(1),
                    to: Hex::new(7, 7),
                    path: vec![Hex::new(7, 7)],
                    stop_on_block: false,
                };
            }
            p.dedupe_first_steps();
            assert_eq!(p.orders, [Order::SkipUnit { unit: UnitId(1) }]);
        }
    }

    #[test]
    fn reservations_keep_closed_border_egress_but_cannot_cross_a_peaceful_border() {
        let mut view = corridor();
        let movement = reserve(&view);
        assert!(matches!(movement[0], Order::MoveUnit { .. }));
        let blocked = view.index(off(5, 3)).unwrap();
        view.tiles[blocked].owner = Some(ENEMY);
        assert_eq!(reserve(&view), [Order::SkipUnit { unit: UnitId(1) }]);
        for col in 3..5 {
            let i = view.index(off(col, 3)).unwrap();
            view.tiles[i].owner = Some(ENEMY);
        }
        assert_eq!(reserve(&view), movement); // Each simulated round approaches the exit.
    }

    #[test]
    fn reservations_do_not_route_a_military_unit_through_a_peaceful_civilian() {
        let mut view = corridor();
        assert!(matches!(reserve(&view)[0], Order::MoveUnit { .. }));
        let foreign = ViewBuilder::new(12, 7)
            .unit(2, ENEMY, UnitKind::Settler, off(5, 3))
            .build();
        view.units.extend(foreign.units);
        assert_eq!(reserve(&view), [Order::SkipUnit { unit: UnitId(1) }]);
    }

    #[test]
    fn confirmed_settler_routes_cross_a_parked_civilian_but_cannot_end_on_it() {
        let view = ViewBuilder::new(12, 10)
            .unit(1, ME, UnitKind::Settler, off(3, 4))
            .unit(2, ME, UnitKind::Settler, off(5, 4))
            .build();
        let plan = |to: Hex, path: Vec<Hex>| {
            let mut planner = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                1,
            );
            let first = Order::MoveUnitPath {
                unit: UnitId(1),
                to,
                path,
                stop_on_block: false,
            };
            planner.orders = vec![first.clone(), Order::SkipUnit { unit: UnitId(2) }];
            planner.dedupe_first_steps();
            (first, planner.orders)
        };
        // The route passes the stationary settler and lands beyond it: kept as submitted.
        let (first, orders) = plan(off(7, 4), (4..=7).map(|col| off(col, 4)).collect());
        assert_eq!(orders, vec![first, Order::SkipUnit { unit: UnitId(2) }]);
        // A route that would end its move on the settler is a conflict: the mover is parked.
        let (_, orders) = plan(off(5, 4), (4..=5).map(|col| off(col, 4)).collect());
        assert_eq!(
            orders,
            vec![
                Order::SkipUnit { unit: UnitId(1) },
                Order::SkipUnit { unit: UnitId(2) },
            ]
        );
    }

    #[test]
    fn a_move_through_a_parked_friend_is_kept_and_one_that_cannot_land_is_not() {
        // A one-tile corridor with a parked soldier in it: the mover crosses it and lands
        // beyond (the resolver's hop). Two parked soldiers in a row cost more to cross than
        // a Spearman has moves, and a parked soldier on the goal cannot be ended on: both
        // are conflicts, as they are when the resolver steps into the friend.
        let corridor = |parked: &[i32]| {
            let mut builder = ViewBuilder::new(12, 7).unit(1, ME, UnitKind::Spearman, off(3, 3));
            for (i, col) in parked.iter().enumerate() {
                builder = builder.unit(10 + i as u32, ME, UnitKind::Spearman, off(*col, 3));
            }
            for row in 0..7 {
                for col in 0..12 {
                    builder = builder.terrain(
                        off(col, row),
                        if row == 3 && (2..=9).contains(&col) {
                            Terrain::Grassland
                        } else {
                            Terrain::Ocean
                        },
                    );
                }
            }
            let mut view = builder.build();
            view.diplomacy.legacy = false;
            view
        };
        let kept = |view: &PlayerView, to: i32| reserve_to(view, off(to, 3));
        let moved = |orders: &[Order]| matches!(orders[0], Order::MoveUnit { .. });
        assert!(moved(&kept(&corridor(&[4]), 8)));
        assert!(!moved(&kept(&corridor(&[4, 5]), 8)));
        assert!(!moved(&kept(&corridor(&[5]), 5)));
        let mut road = corridor(&[4, 5]);
        let start = road.index(off(3, 3)).unwrap();
        road.tiles[start].road = legatum_core::roads::NODE;
        assert!(moved(&kept(&road, 8)));
        assert!(!moved(&kept(&road, 5)));
    }

    #[test]
    fn confirmed_settler_routes_reserve_later_round_arrivals() {
        let view = ViewBuilder::new(12, 10)
            .unit(1, ME, UnitKind::Settler, off(3, 4))
            .unit(2, ME, UnitKind::Settler, off(6, 4))
            .build();
        let mut planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        let first = Order::MoveUnitPath {
            unit: UnitId(1),
            to: off(5, 4),
            path: vec![off(4, 4), off(5, 4)],
            stop_on_block: false,
        };
        planner.orders = vec![
            first.clone(),
            Order::MoveUnit {
                unit: UnitId(2),
                to: off(5, 4),
            },
        ];
        planner.dedupe_first_steps();
        assert_eq!(
            planner.orders,
            vec![first, Order::SkipUnit { unit: UnitId(2) }]
        );
    }
    #[test]
    fn movers_that_claim_one_tile_in_one_round_take_turns_instead_of_losing_the_turn() {
        // Two soldiers cross the same tile on their first step: unit 1 moves east through it,
        // unit 2 south. The resolver gives the tile to the lower id and the other waits a round
        // with its moves, then both arrive (`rules::movement` step 5), so neither order is
        // cancelled, whichever the planner ranked first.
        let view = ViewBuilder::new(12, 8)
            .unit(1, ME, UnitKind::Spearman, Hex::new(4, 5))
            .unit(2, ME, UnitKind::Spearman, Hex::new(5, 4))
            .build();
        let east = Order::MoveUnit {
            unit: UnitId(1),
            to: Hex::new(6, 5),
        };
        let south = Order::MoveUnit {
            unit: UnitId(2),
            to: Hex::new(5, 6),
        };
        for orders in [
            vec![east.clone(), south.clone()],
            vec![south.clone(), east.clone()],
        ] {
            let mut planner = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                1,
            );
            planner.orders = orders.clone();
            planner.dedupe_first_steps();
            assert_eq!(planner.orders, orders);
        }
    }

    #[test]
    fn clearing_melee_assault_group_does_not_cancel_itself_on_advance_tie() {
        // Two friendly Spearmen beside a 0-HP enemy city with a 15-HP garrison both qualify for
        // `clears`. The lower ID advances into the city and the other stays put after fighting
        // with 0 moves left; `dedupe_first_steps` must not treat that advance tie as a second-round
        // collision and cancel the whole assault group to `SkipUnit`.
        let target = Hex::new(5, 5);
        let mut view = ViewBuilder::new(12, 8)
            .unit(1, ME, UnitKind::Spearman, Hex::new(4, 5))
            .unit(2, ME, UnitKind::Spearman, Hex::new(5, 4))
            .city(10, ENEMY, target, 2)
            .unit_hp(3, ENEMY, UnitKind::Spearman, target, 15)
            .build();
        view.cities.iter_mut().find(|c| c.pos == target).unwrap().hp = 0;
        assert!(view.at_war(ME, ENEMY));
        let orders = vec![
            Order::MoveUnit {
                unit: UnitId(1),
                to: target,
            },
            Order::MoveUnit {
                unit: UnitId(2),
                to: target,
            },
        ];
        let mut planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Sparta),
            Faction::Sparta,
            1,
        );
        planner.orders = orders.clone();
        planner.assault_groups.push(vec![UnitId(1), UnitId(2)]);
        planner.assault_attacks.insert(UnitId(1));
        planner.assault_attacks.insert(UnitId(2));
        planner.dedupe_first_steps();
        assert_eq!(planner.orders, orders);
    }
}
