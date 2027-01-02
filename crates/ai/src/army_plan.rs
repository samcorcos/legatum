//! Shared single-pass Named Army planner (#4845).
//!
//! Plans ALL of a seat's persistent Armies (`Formation`s) in ONE shared pass:
//! - Clones and sanitizes `PlayerView` once (never promotes, pillages, spends Gold, or touches
//!   aircraft/diplomacy).
//! - Shares threat computation, city-danger detection, `Planner::plan_military()`, and bounded
//!   `joint_tactics::choose()` across all Armies of the seat.
//! - Walks Armies in deterministic `FormationId` order, reserving destination tiles and targets so
//!   two Armies never collide on the same tile or target.
//! - Units outside Armies and units with direct manual orders count as fixed pieces that do not
//!   move.
//! - Enforces strict per-Army city boundaries (no unit enters, routes through, or fires on an
//!   enemy city outside its Army's goal).

use crate::{ScriptedBrain, scripted::Planner, search::SearchConfig};
use legatum_core::{
    AiDifficulty, CityId, Hex, Order, PlayerView, UnitId, UnitKind, data,
    formations::{self, Formation},
    rules::units::order_unit,
    view::{CityView, UnitView},
};
use std::collections::{BTreeMap, BTreeSet};

/// Max distance a `Hold` Army unit may chase enemies from its assigned city.
const HOLD_CHASE_RADIUS: i32 = 4;

/// Shared seat-level goal summary passed into `ScriptedBrain` / `joint_tactics` so Attack theaters
/// and conquest targeting only consider cities authorized by the seat's active Armies.
#[derive(Clone, Debug, Default)]
pub struct ArmyGoal {
    /// Primary active Assault target (first active Assault Army in `FormationId` order), if any.
    pub target: Option<CityId>,
    /// Union of enemy cities authorized across all of this seat's Armies.
    pub open: BTreeSet<CityId>,
}

/// Bounded 3-turn tactical look-ahead profile for Named Armies: retains multi-turn siege
/// coordination (10 units/theater, 3 foe modes) while keeping planning fast in WASM.
fn tactics_config() -> SearchConfig {
    SearchConfig {
        joint_tactics_depth: 1,
        joint_tactics_budget: 140,
        ..SearchConfig::experimental_tactics()
    }
}

struct FormationSpec {
    units: BTreeSet<UnitId>,
    /// Enemy cities this specific Army may enter or attack.
    open: BTreeSet<CityId>,
    /// Active assault target for this turn (`None` when holding or paused to save an occupied city).
    effective_target: Option<CityId>,
    /// Anchor city when holding or when paused to protect an endangered occupied city.
    hold_anchor: CityId,
}

/// Plan orders for ALL of a seat's Armies in ONE shared pass.
///
/// `formations` should be sorted by `FormationId` (guaranteed by `formations::current`).
/// `fixed` are the explicit orders already submitted by the player this turn; any unit ordered in
/// `fixed` or listed in `formation.by_hand` keeps its manual order and counts as a fixed piece.
pub fn plan_formations(view: &PlayerView, formations: &[Formation], fixed: &[Order]) -> Vec<Order> {
    if formations.is_empty() {
        return Vec::new();
    }

    // 1. Shared seat-level view and unit partitioning (done once).
    let mut v = view.clone();
    for u in v.units.iter_mut().filter(|u| u.owner == view.me) {
        // Promotions and pillages are player choices; the Army planner must never emit them.
        u.promotion_choices = None;
        u.pillage = None;
    }

    let mut by_hand: BTreeSet<UnitId> = formations
        .iter()
        .flat_map(|f| f.by_hand.iter().copied())
        .collect();
    for id in fixed.iter().filter_map(order_unit) {
        by_hand.insert(id);
    }

    let unit_by_id: BTreeMap<UnitId, usize> = v
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.owner == v.me)
        .map(|(i, u)| (u.id, i))
        .collect();
    let city_by_id: BTreeMap<CityId, usize> = v
        .cities
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id, i))
        .collect();

    // Precompute threatened own cities and endangered occupied cities once for the seat.
    let own_threatened: BTreeSet<CityId> = v
        .cities
        .iter()
        .filter(|c| c.owner == v.me && formations::city_threat(&v, c.pos))
        .map(|c| c.id)
        .collect();

    let occupied_in_danger: BTreeSet<CityId> = v
        .cities
        .iter()
        .filter(|c| {
            if c.owner != v.me || c.occupied_from.is_none() {
                return false;
            }
            let close_foe = v.units.iter().any(|e| {
                e.military
                    && !data::is_aircraft(e.kind)
                    && e.owner != v.me
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(c.pos) <= 3
            });
            if close_foe {
                return true;
            }
            let garrison = v.units.iter().find(|u| u.owner == v.me && u.pos == c.pos);
            match garrison {
                None => true,
                Some(g) => g.hp < 55,
            }
        })
        .map(|c| c.id)
        .collect();

    // Build per-formation specs in deterministic FormationId order.
    let mut sorted_indices: Vec<usize> = (0..formations.len()).collect();
    sorted_indices.sort_by_key(|&i| formations[i].id);

    let mut all_managed: BTreeSet<UnitId> = BTreeSet::new();
    let mut union_open: BTreeSet<CityId> = BTreeSet::new();
    let mut primary_target: Option<CityId> = None;
    let mut specs: Vec<(usize, FormationSpec)> = Vec::with_capacity(formations.len());

    // Own cities occupied by an enemy can always be retaken without breaching any enemy city rule.
    let own_occupied_by_enemy: BTreeSet<CityId> = v
        .cities
        .iter()
        .filter(|c| c.owner != v.me && c.occupied_from == Some(v.me))
        .map(|c| c.id)
        .collect();

    for &idx in &sorted_indices {
        let f = &formations[idx];
        let mut f_units = BTreeSet::new();
        for &uid in &f.units {
            if by_hand.contains(&uid) {
                continue;
            }
            let Some(&ui) = unit_by_id.get(&uid) else {
                continue;
            };
            let u = &v.units[ui];
            // Occupation-locked garrisons cannot move or fire; treat as fixed in their city.
            if u.occupation_lock.is_some() {
                continue;
            }
            f_units.insert(uid);
            all_managed.insert(uid);
        }

        let mut open = own_occupied_by_enemy.clone();
        if let Some(cid) = f.authorized_enemy_city()
            && let Some(&ci) = city_by_id.get(&cid)
        {
            let c = &v.cities[ci];
            if c.owner != v.me && v.at_war(v.me, c.owner) {
                open.insert(cid);
            }
        }

        let raw_target = f.assault_target(&v);
        let mut hold_anchor = f.goal.city();
        let mut effective_target = raw_target;

        // If this Army is assaulting, check whether an occupied city on its front is endangered.
        // If so, pause pushing forward (unless the target city is already at 0 HP with an adjacent
        // melee captor) so the Army stabilizes and protects what it took before moving on.
        if let Some(target_id) = raw_target
            && let Some(&tci) = city_by_id.get(&target_id)
        {
            let target_city = &v.cities[tci];
            let free_capture = target_city.hp == 0
                && f_units.iter().any(|uid| {
                    let u = &v.units[unit_by_id[uid]];
                    u.ranged == 0 && u.pos.distance(target_city.pos) <= u.max_moves
                });
            if !free_capture {
                let endangered = occupied_in_danger
                    .iter()
                    .copied()
                    .filter(|cid| {
                        let cpos = v.cities[city_by_id[cid]].pos;
                        cpos.distance(target_city.pos) <= 10
                            || f_units
                                .iter()
                                .any(|uid| v.units[unit_by_id[uid]].pos.distance(cpos) <= 6)
                    })
                    .min_by_key(|cid| {
                        let cpos = v.cities[city_by_id[cid]].pos;
                        (cpos.distance(target_city.pos), *cid)
                    });
                if let Some(danger_city) = endangered {
                    effective_target = None;
                    hold_anchor = danger_city;
                }
            }
        }

        if let Some(t) = effective_target
            && primary_target.is_none()
        {
            primary_target = Some(t);
        }
        union_open.extend(open.iter().copied());

        specs.push((
            idx,
            FormationSpec {
                units: f_units,
                open,
                effective_target,
                hold_anchor,
            },
        ));
    }

    if all_managed.is_empty() {
        return Vec::new();
    }

    // Fixed pieces: all own units outside `all_managed` (unassigned, by_hand, occupation-locked)
    // plus any destination tiles from `fixed` orders.
    let mut reserved_tiles: BTreeSet<Hex> = v
        .units
        .iter()
        .filter(|u| u.owner == v.me && !all_managed.contains(&u.id))
        .map(|u| u.pos)
        .collect();
    for o in fixed {
        match o {
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
                reserved_tiles.insert(*to);
            }
            _ => {}
        }
    }

    // 2. Single shared military + tactical search pass for all managed units of the seat.
    let mut brain =
        ScriptedBrain::with_difficulty(v.faction_of(v.me), 0, v.me, AiDifficulty::Normal)
            .with_search(tactics_config());
    brain.allocation.protected_units = v
        .units
        .iter()
        .filter(|u| u.owner == v.me && !all_managed.contains(&u.id))
        .map(|u| u.id)
        .collect();
    brain.goal = Some(ArmyGoal {
        target: primary_target,
        open: union_open.clone(),
    });

    let scripted_orders = {
        let mut p = Planner::new(&v, brain.knobs, brain.faction, brain.seed);
        p.difficulty = brain.difficulty;
        p.decisions = brain.planner_decisions();
        p.allocation = brain.allocation.clone();
        let _ = p.conquest_city.set(primary_target);
        let strike = p.choose_strike().filter(|s| Some(s.city) == primary_target);
        let _ = p.strike_plan.set(strike);
        p.ctx.enemy_cities.retain(|c| union_open.contains(&c.id));
        p.orders = fixed.to_vec();
        p.plan_military();
        p.dedupe_first_steps();
        p.supported_defence_orders();
        p.protect_occupations();
        p.orders
    };

    let (searched_orders, _) = crate::search::joint_tactics::choose(
        &brain,
        brain.search.as_ref().expect("tactics search set"),
        &v,
        scripted_orders,
        &brain.allocation,
    );

    let mut shared_by_unit: BTreeMap<UnitId, Order> = BTreeMap::new();
    for o in searched_orders {
        if let Some(uid) = order_unit(&o)
            && all_managed.contains(&uid)
            && !shared_by_unit.contains_key(&uid)
        {
            shared_by_unit.insert(uid, o);
        }
    }

    // 3. Deterministic FormationId-ordered walk: accept valid shared orders, reserve tiles/targets,
    // and apply per-Army Hold / Assault coordination for idle units.
    let mut final_orders: Vec<Order> = Vec::new();
    let mut given_units: BTreeSet<UnitId> = BTreeSet::new();

    for (idx, spec) in &specs {
        let f = &formations[*idx];
        if spec.units.is_empty() {
            continue;
        }
        let anchor_pos = city_by_id
            .get(&spec.hold_anchor)
            .map(|&ci| v.cities[ci].pos);
        let is_holding = spec.effective_target.is_none();

        // 3a. Accept valid orders from the shared tactical pass for this Army.
        let mut army_out: BTreeMap<UnitId, Order> = BTreeMap::new();
        for &uid in &spec.units {
            let Some(o) = shared_by_unit.get(&uid) else {
                continue;
            };
            if !army_allowed(&v, &spec.units, &spec.open, &own_threatened, o) {
                continue;
            }
            if is_holding
                && let Some(apos) = anchor_pos
                && let Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } = o
            {
                let u = &v.units[unit_by_id[&uid]];
                let cur_d = u.pos.distance(apos);
                let new_d = to.distance(apos);
                // Hold Armies stay inside their defense zone without over-chasing.
                if (cur_d <= HOLD_CHASE_RADIUS && new_d > HOLD_CHASE_RADIUS)
                    || (cur_d > HOLD_CHASE_RADIUS && new_d > cur_d)
                {
                    continue;
                }
            }
            if let Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } = o {
                let enemy_here = v
                    .units
                    .iter()
                    .any(|e| e.owner != v.me && v.at_war(v.me, e.owner) && e.pos == *to)
                    || v.cities
                        .iter()
                        .any(|c| c.owner != v.me && v.at_war(v.me, c.owner) && c.pos == *to);
                if !enemy_here && reserved_tiles.contains(to) {
                    continue;
                }
                if !enemy_here {
                    reserved_tiles.insert(*to);
                }
            }
            army_out.insert(uid, o.clone());
        }

        // 3b. Goal-specific coordination for idle/unassigned units of this Army.
        if is_holding {
            if let Some(apos) = anchor_pos {
                coordinate_hold(
                    &v,
                    &unit_by_id,
                    &city_by_id,
                    &own_threatened,
                    &occupied_in_danger,
                    spec,
                    apos,
                    &mut reserved_tiles,
                    &mut army_out,
                );
            }
        } else if let Some(target_id) = spec.effective_target
            && let Some(&tci) = city_by_id.get(&target_id)
        {
            let target_city = &v.cities[tci];
            coordinate_assault(
                &v,
                &unit_by_id,
                &own_threatened,
                spec,
                target_city,
                &mut reserved_tiles,
                &mut army_out,
            );
        }

        // 3c. Emit orders for this Army; any unit still idle gets SkipUnit so nothing waits.
        for &uid in &spec.units {
            let order = army_out
                .remove(&uid)
                .unwrap_or(Order::SkipUnit { unit: uid });
            if given_units.insert(uid) {
                final_orders.push(order);
            }
        }
        // Also ensure occupation-locked units of this formation don't ask for orders if needed.
        for &uid in &f.units {
            if !by_hand.contains(&uid)
                && !given_units.contains(&uid)
                && unit_by_id.contains_key(&uid)
            {
                given_units.insert(uid);
                final_orders.push(Order::SkipUnit { unit: uid });
            }
        }
    }

    final_orders
}

/// Hold coordination: relieve empty or wounded garrisons in the anchor/nearby occupied cities,
/// and pull idle fit units into a defensive ring around the anchor city.
#[allow(clippy::too_many_arguments)]
fn coordinate_hold(
    v: &PlayerView,
    unit_by_id: &BTreeMap<UnitId, usize>,
    city_by_id: &BTreeMap<CityId, usize>,
    own_threatened: &BTreeSet<CityId>,
    occupied_in_danger: &BTreeSet<CityId>,
    spec: &FormationSpec,
    anchor_pos: Hex,
    reserved_tiles: &mut BTreeSet<Hex>,
    army_out: &mut BTreeMap<UnitId, Order>,
) {
    // 1. Relieve empty or hurt garrisons in anchor and nearby endangered occupied cities.
    let mut defend_cities: Vec<CityId> = Vec::new();
    if let Some(&ci) = city_by_id.get(&spec.hold_anchor)
        && v.cities[ci].owner == v.me
    {
        defend_cities.push(spec.hold_anchor);
    }
    for &cid in occupied_in_danger {
        if !defend_cities.contains(&cid) && v.cities[city_by_id[&cid]].pos.distance(anchor_pos) <= 6
        {
            defend_cities.push(cid);
        }
    }

    for cid in defend_cities {
        let c = &v.cities[city_by_id[&cid]];
        let guard = v.units.iter().find(|u| u.owner == v.me && u.pos == c.pos);
        let needs_relief = match guard {
            None => own_threatened.contains(&cid) || c.occupied_from.is_some(),
            Some(g) => g.hp < 55,
        };
        if !needs_relief || reserved_tiles.contains(&c.pos) {
            continue;
        }
        let guard_hp = guard.map_or(0, |g| g.hp);
        let candidate = spec
            .units
            .iter()
            .copied()
            .map(|uid| &v.units[unit_by_id[&uid]])
            .filter(|u| {
                u.pos != c.pos
                    && u.hp >= 65.max(guard_hp + 15)
                    && u.pos.distance(c.pos) <= 5
                    && !standing_in_threatened_city(v, u, own_threatened)
                    && is_idle(army_out.get(&u.id))
            })
            .filter_map(|u| {
                let steps = v.movement_path(v.me, u.kind, u.pos, c.pos)?.len() as i32;
                Some((u, steps))
            })
            .min_by_key(|(u, steps)| (*steps, -u.hp, u.id));
        if let Some((u, _)) = candidate {
            let o = Order::MoveUnit {
                unit: u.id,
                to: c.pos,
            };
            if army_allowed(v, &spec.units, &spec.open, own_threatened, &o) {
                reserved_tiles.insert(c.pos);
                army_out.insert(u.id, o);
            }
        }
    }

    // 1.5. Counter-attack enemy raiders within 3 tiles of anchor_pos with idle ranged units.
    let terrain = |h| v.tile(h).and_then(|t| t.terrain);
    let clear = |a, b| legatum_core::los::visible(a, b, terrain);
    for &uid in &spec.units {
        let u = &v.units[unit_by_id[&uid]];
        if u.ranged == 0 || !is_idle(army_out.get(&u.id)) {
            continue;
        }
        let target = v
            .units
            .iter()
            .filter(|e| {
                e.military
                    && !data::is_aircraft(e.kind)
                    && e.owner != v.me
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(anchor_pos) <= 3
                    && u.pos.distance(e.pos) <= u.range
                    && v.tile(e.pos).is_some_and(|t| t.visible)
                    && clear(u.pos, e.pos)
            })
            .min_by_key(|e| (e.pos.distance(anchor_pos), e.hp, e.id))
            .map(|e| e.pos);
        if let Some(target) = target {
            let o = Order::RangedAttack { unit: u.id, target };
            if army_allowed(v, &spec.units, &spec.open, own_threatened, &o) {
                army_out.insert(u.id, o);
            }
        }
    }

    // 2. Gather idle fit units into defensive rings [1, 2] around anchor_pos.
    let mut idle: Vec<&UnitView> = spec
        .units
        .iter()
        .copied()
        .map(|uid| &v.units[unit_by_id[&uid]])
        .filter(|u| {
            u.hp >= 55
                && u.pos.distance(anchor_pos) > 2
                && u.pos.distance(anchor_pos) <= 20
                && !standing_in_threatened_city(v, u, own_threatened)
                && is_idle(army_out.get(&u.id))
        })
        .collect();
    idle.sort_by_key(|u| (u.pos.distance(anchor_pos), u.id));

    for u in idle {
        let spot = [1, 2]
            .into_iter()
            .flat_map(|r| anchor_pos.ring(r))
            .filter(|h| {
                !reserved_tiles.contains(h)
                    && v.tile(*h)
                        .and_then(|t| t.terrain)
                        .is_some_and(|t| t.is_land())
                    && !v.cities.iter().any(|c| c.pos == *h)
                    && !v.units.iter().any(|other| other.pos == *h)
                    && v.movement_path(v.me, u.kind, u.pos, *h).is_some()
            })
            .min_by_key(|h| {
                let def_bonus = v
                    .tile(*h)
                    .and_then(|t| t.terrain)
                    .map_or(0, |t| t.defense_bonus());
                (
                    h.distance(anchor_pos),
                    -def_bonus,
                    h.distance(u.pos),
                    h.q,
                    h.r,
                )
            });
        if let Some(to) = spot {
            let o = Order::MoveUnit { unit: u.id, to };
            if army_allowed(v, &spec.units, &spec.open, own_threatened, &o) {
                reserved_tiles.insert(to);
                army_out.insert(u.id, o);
            }
        }
    }
}

/// Assault coordination:
/// 1. When genuinely superior (accounting for wider 5-tile defenders, remembered threats, and
///    enemy bombers so late-game armies don't suicide into modern air/armour counters), idle fit
///    units near the target join the assault (`storm_safe`). Works for Armies as small as 2!
/// 2. Far idle fit units away from enemies march to a safe staging ring (5-6 tiles out, or 3-4 for
///    small unopposed armies) outside enemy strike range.
fn coordinate_assault(
    v: &PlayerView,
    unit_by_id: &BTreeMap<UnitId, usize>,
    own_threatened: &BTreeSet<CityId>,
    spec: &FormationSpec,
    city: &CityView,
    reserved_tiles: &mut BTreeSet<Hex>,
    army_out: &mut BTreeMap<UnitId, Order>,
) {
    let near: Vec<&UnitView> = spec
        .units
        .iter()
        .copied()
        .map(|uid| &v.units[unit_by_id[&uid]])
        .filter(|u| u.pos.distance(city.pos) <= 6)
        .collect();

    if strong_safe(v, city, &near) {
        let idle_near: Vec<&UnitView> = near
            .iter()
            .copied()
            .filter(|u| {
                u.hp >= 70
                    && !standing_in_threatened_city(v, u, own_threatened)
                    && !v.cities.iter().any(|c| {
                        c.owner == v.me
                            && u.pos.distance(c.pos) <= 2
                            && own_threatened.contains(&c.id)
                    })
                    && is_idle(army_out.get(&u.id))
            })
            .collect();
        for o in storm_safe(v, city, &idle_near, reserved_tiles) {
            if army_allowed(v, &spec.units, &spec.open, own_threatened, &o)
                && let Some(uid) = order_unit(&o)
            {
                army_out.insert(uid, o);
            }
        }
    }

    // Far idle fit units away from enemy units/cities march up to a safe staging ring.
    let near_enemies = v.units.iter().any(|e| {
        e.military
            && !data::is_aircraft(e.kind)
            && v.at_war(v.me, e.owner)
            && e.pos.distance(city.pos) <= 4
    });
    let staging_rings: [i32; 2] = if !near_enemies && spec.units.len() <= 3 {
        [3, 4]
    } else {
        [5, 6]
    };
    let min_march_dist = staging_rings[1];

    let mut far: Vec<&UnitView> = spec
        .units
        .iter()
        .copied()
        .map(|uid| &v.units[unit_by_id[&uid]])
        .filter(|u| {
            u.hp >= 70
                && u.pos.distance(city.pos) > min_march_dist
                && u.pos.distance(city.pos) <= 22
                && !standing_in_threatened_city(v, u, own_threatened)
                && !v.units.iter().any(|e| {
                    e.military
                        && !data::is_aircraft(e.kind)
                        && v.at_war(v.me, e.owner)
                        && e.pos.distance(u.pos) <= 6
                })
                && !v
                    .cities
                    .iter()
                    .any(|c| v.at_war(v.me, c.owner) && c.pos.distance(u.pos) <= 6)
                && !v.cities.iter().any(|c| {
                    c.owner == v.me && u.pos.distance(c.pos) <= 3 && own_threatened.contains(&c.id)
                })
                && is_idle(army_out.get(&u.id))
        })
        .collect();
    far.sort_by_key(|u| (u.pos.distance(city.pos), u.id));

    for u in far {
        let safe = |h: &Hex| {
            !v.units.iter().any(|e| {
                e.military
                    && !data::is_aircraft(e.kind)
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(*h) <= 3
            }) && !v
                .cities
                .iter()
                .any(|c| v.at_war(v.me, c.owner) && c.pos.distance(*h) <= 3)
        };
        let mut candidates: Vec<Hex> = staging_rings
            .into_iter()
            .flat_map(|r| city.pos.ring(r))
            .filter(|h| {
                !reserved_tiles.contains(h)
                    && safe(h)
                    && v.tile(*h)
                        .and_then(|t| t.terrain)
                        .is_some_and(|t| t.is_land())
                    && !v.cities.iter().any(|c| c.pos == *h)
                    && !v.units.iter().any(|other| other.pos == *h)
            })
            .collect();
        candidates.sort_by_key(|h| (h.distance(u.pos), h.q, h.r));
        for to in candidates.into_iter().take(12) {
            let o = Order::MoveUnit { unit: u.id, to };
            if v.movement_path(v.me, u.kind, u.pos, to).is_some()
                && army_allowed(v, &spec.units, &spec.open, own_threatened, &o)
            {
                reserved_tiles.insert(to);
                army_out.insert(u.id, o);
                break;
            }
        }
    }
}

/// Safe superiority check for pressing idle units into an assault.
/// Counts visible enemies within 3 tiles plus city/Walls, while holding back open-field storming
/// against intact cities when enemy bombers are actively operating in the war.
fn strong_safe(v: &PlayerView, city: &CityView, group: &[&UnitView]) -> bool {
    if group.is_empty() {
        return false;
    }
    let power = crate::strength::power;
    let ours: i32 = group
        .iter()
        .filter(|u| u.hp >= 50 && u.pos.distance(city.pos) <= 6)
        .map(|u| power(u))
        .sum();
    if ours == 0 {
        return false;
    }
    let foes: Vec<i32> = v
        .units
        .iter()
        .filter(|u| {
            u.military
                && !data::is_aircraft(u.kind)
                && v.at_war(v.me, u.owner)
                && u.pos.distance(city.pos) <= 3
        })
        .map(power)
        .collect();
    let avg_unit = (ours / group.len().max(1) as i32).max(1);
    let one = foes.iter().copied().max().unwrap_or(avg_unit);

    // Enemy bombers operating against us make blind open-field storming of intact cities suicidal.
    let is_bomber = |k: UnitKind| {
        matches!(
            k,
            UnitKind::Biplane | UnitKind::Bomber | UnitKind::JetBomber | UnitKind::StealthBomber
        )
    };
    let enemy_bombers = v
        .air_sightings
        .iter()
        .any(|s| s.owner == city.owner && is_bomber(s.kind))
        || v.air_contacts.iter().any(|c| {
            c.owner == city.owner
                && v.turn.saturating_sub(c.turn) <= 3
                && c.kind.is_none_or(is_bomber)
        });
    if enemy_bombers && city.hp > 60 {
        return false;
    }

    let defense = foes.iter().sum::<i32>() + one * (1 + i32::from(city.walls));
    ours >= 2 * defense
}

/// Send idle fit units of a superior Assault force onto the city while respecting `reserved_tiles`.
fn storm_safe(
    v: &PlayerView,
    city: &CityView,
    group: &[&UnitView],
    reserved_tiles: &mut BTreeSet<Hex>,
) -> Vec<Order> {
    let terrain = |h| v.tile(h).and_then(|t| t.terrain);
    let clear = |a, b| legatum_core::los::visible(a, b, terrain);
    let mut out = Vec::new();
    for u in group {
        if u.ranged == 0 {
            out.push(Order::MoveUnit {
                unit: u.id,
                to: city.pos,
            });
            continue;
        }
        let shot = |at: Hex| {
            u.pos.distance(at) <= u.range
                && v.tile(at).is_some_and(|t| t.visible)
                && clear(u.pos, at)
        };
        let target = if shot(city.pos) {
            Some(city.pos)
        } else {
            v.units
                .iter()
                .filter(|e| {
                    e.military
                        && !data::is_aircraft(e.kind)
                        && v.at_war(v.me, e.owner)
                        && shot(e.pos)
                })
                .min_by_key(|e| (e.hp, e.id))
                .map(|e| e.pos)
        };
        if let Some(target) = target {
            out.push(Order::RangedAttack { unit: u.id, target });
        } else if let Some(to) = (1..=u.range)
            .flat_map(|r| city.pos.ring(r))
            .filter(|h| {
                terrain(*h).is_some_and(|t| t.is_land())
                    && clear(*h, city.pos)
                    && !reserved_tiles.contains(h)
                    && !v.units.iter().any(|other| other.pos == *h)
                    && !v.cities.iter().any(|c| c.pos == *h)
                    && !v.units.iter().any(|e| {
                        e.military
                            && !data::is_aircraft(e.kind)
                            && v.at_war(v.me, e.owner)
                            && e.pos.distance(*h) <= 1
                    })
                    && v.movement_path(v.me, u.kind, u.pos, *h).is_some()
            })
            .min_by_key(|h| (h.distance(u.pos), h.q, h.r))
        {
            reserved_tiles.insert(to);
            out.push(Order::MoveUnit { unit: u.id, to });
        }
    }
    out
}

fn is_idle(order: Option<&Order>) -> bool {
    matches!(
        order,
        None | Some(Order::SkipUnit { .. } | Order::SleepUnit { .. })
    )
}

fn standing_in_threatened_city(
    v: &PlayerView,
    u: &UnitView,
    own_threatened: &BTreeSet<CityId>,
) -> bool {
    v.cities
        .iter()
        .any(|c| c.owner == v.me && c.pos == u.pos && own_threatened.contains(&c.id))
}

/// Hard per-Army order filter:
/// - Only moves, ranged attacks, Skip, and Sleep (never Gold spending, upgrades, builds,
///   promotions, pillaging, founding, or disbanding).
/// - Never enters, routes through, or fires on an enemy city outside `open`.
/// - Never marches a garrison out of a threatened own city.
fn army_allowed(
    v: &PlayerView,
    army_units: &BTreeSet<UnitId>,
    open: &BTreeSet<CityId>,
    own_threatened: &BTreeSet<CityId>,
    o: &Order,
) -> bool {
    let Some(u) = order_unit(o)
        .filter(|id| army_units.contains(id))
        .and_then(|id| v.units.iter().find(|u| u.id == id))
    else {
        return false;
    };
    let closed = |at: Hex| {
        v.cities
            .iter()
            .any(|c| c.pos == at && c.owner != v.me && !open.contains(&c.id))
    };
    let guards = || standing_in_threatened_city(v, u, own_threatened);
    match o {
        Order::MoveUnit { to, .. } => {
            !guards()
                && !closed(*to)
                && v.movement_path(v.me, u.kind, u.pos, *to)
                    .is_none_or(|path| !path.iter().any(|h| closed(*h)))
        }
        Order::MoveUnitPath { to, path, .. } => {
            !guards() && !closed(*to) && !path.iter().any(|h| closed(*h))
        }
        Order::RangedAttack { target, .. } => !closed(*target),
        Order::SkipUnit { .. } | Order::SleepUnit { .. } => true,
        _ => false,
    }
}
