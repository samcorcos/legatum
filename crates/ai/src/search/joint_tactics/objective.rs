//! Fixed-force city objectives for the combat lab. No strategic or economic orders.
use super::*;

thread_local! { pub static RELAXED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; } // DEV rival

#[derive(Debug)]
pub struct Plan {
    pub orders: Vec<Order>,
    /// Deliberate holds before legality checks. A failed move or shot is never rest.
    pub rests: Vec<UnitId>,
    pub alternatives: usize,
    pub losses: Option<(usize, usize)>,
    pub turns: Option<u32>,
    pub tactic: &'static str,
}

/// Compare the same squad restarts as Normal, but only for the named city and roster.
/// None hands control back before a dangerous or unsupported engagement.
pub fn plan(
    view: &PlayerView,
    target: CityId,
    members: &[UnitId],
    casualties: usize,
) -> Option<Plan> {
    plan_with_orders(view, target, members, casualties, members.len(), &[])
}

/// Keep explicit orders and other groups fixed in the first simulated turn.
pub fn plan_with_orders(
    view: &PlayerView,
    target: CityId,
    members: &[UnitId],
    casualties: usize,
    committed: usize,
    fixed: &[Order],
) -> Option<Plan> {
    let me = view.me;
    // The limit is for the original force. Recalculating it on survivors
    // alone lets a siege lose a third of the army repeatedly.
    let relaxed = RELAXED.get();
    let budget = ((committed + casualties) / 3).max(usize::from(relaxed));
    if casualties > budget {
        return None;
    }
    let city = view.cities.iter().find(|c| c.id == target)?;
    let defend = city.owner == me;
    let enemy = if defend {
        view.units
            .iter()
            .filter(|u| {
                u.owner != me
                    && !u.owner.is_barbarian()
                    && view.at_war(me, u.owner)
                    && is_combat_unit(u.kind)
                    && u.pos.distance(city.pos) <= 3
            })
            .min_by_key(|u| (u.pos.distance(city.pos), u.id))?
            .owner
    } else {
        city.owner
    };
    if !view.at_war(me, enemy)
        || !relaxed
            && view.units.iter().any(|u| {
                u.pos.distance(city.pos) <= 6
                    && u.owner != me
                    && u.owner != enemy
                    && (u.owner.is_barbarian() || view.at_war(me, u.owner))
            })
    {
        return None;
    }
    let profile = TacticsProfile {
        roster_only: true,
        ..TacticsProfile::from_depth_and_air(1, false)
    };
    let mut units: Vec<_> = view
        .units
        .iter()
        .filter(|u| {
            u.owner == me
                && u.occupation_lock.is_none()
                && members.contains(&u.id)
                && is_combat_unit(u.kind)
        })
        .map(|u| u.id)
        .collect();
    units.sort();
    if units.is_empty() || units.len() > profile.max_theater_units || units.len() != members.len() {
        return None;
    }
    // Keep distant units out of the arena until they can participate. Route only
    // as far as this turn allows. Stop short of visible threats and occupied tiles.
    let mut march = Vec::new();
    let mut local_ids = Vec::new();
    let mut reserved: BTreeSet<_> = fixed
        .iter()
        .filter_map(|o| match *o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if view.units.iter().any(|u| u.id == unit && u.owner == me) =>
            {
                Some(to)
            }
            _ => None,
        })
        .collect();
    for id in units {
        let u = view.units.iter().find(|u| u.id == id)?;
        let contact = view
            .units
            .iter()
            .any(|e| e.owner == enemy && e.pos.distance(u.pos) <= 3);
        if u.pos.distance(city.pos) <= profile.arena_window && (defend || city.visible || contact) {
            local_ids.push(id);
            continue;
        }
        let path = legatum_core::path::find_path_by_step(
            view.tiles.terrain_map(view.width, view.height),
            u.pos,
            city.pos,
            |from, to| {
                if foreign_city(view, to, target)
                    || !view.can_step_borders(me, u.kind, from, to)
                    || view.units.iter().any(|e| {
                        e.pos == to && to != city.pos && e.owner != me && !view.at_war(me, e.owner)
                    })
                {
                    return None;
                }
                view.unit_step_cost_from(u, from, to)
            },
        )
        .unwrap_or_default();
        let mut from = u.pos;
        let mut left = u.max_moves;
        let mut destination = None;
        for (i, &to) in path.iter().enumerate() {
            if to == city.pos
                || left <= 0
                || view.units.iter().any(|e| {
                    e.owner != me
                        && (e.pos == to
                            || (e.pos.distance(to) <= 1
                                && (e.owner.is_barbarian() || view.at_war(me, e.owner))))
                })
            {
                break;
            }
            let Some(cost) = view.unit_step_cost_from(u, from, to) else {
                break;
            };
            if left < cost && from != u.pos {
                break;
            }
            left -= cost;
            from = to;
            if !reserved.contains(&to) && !view.units.iter().any(|e| e.pos == to) {
                destination = Some((to, i + 1));
            }
        }
        if let Some((to, n)) = destination {
            reserved.insert(to);
            march.push(if n == 1 {
                Order::MoveUnit { unit: id, to }
            } else {
                Order::MoveUnitPath {
                    unit: id,
                    to,
                    path: path[..n].to_vec(),
                    stop_on_block: false,
                }
            });
        } else {
            march.push(Order::SkipUnit { unit: id });
        }
    }
    if local_ids.is_empty() {
        if !march
            .iter()
            .any(|o| matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. }))
        {
            return None;
        }
        return Some(Plan {
            orders: march,
            rests: Vec::new(),
            alternatives: 0,
            losses: None,
            turns: None,
            tactic: "approach",
        });
    }
    let incoming_captor = view.units.iter().any(|u| {
        members.contains(&u.id) && !local_ids.contains(&u.id) && data::attacks_in_melee(u.kind)
    });
    let units = local_ids;
    let theater = Theater {
        kind: if defend {
            TheaterKind::Defend
        } else {
            TheaterKind::Attack
        },
        center: city.pos,
        city: Some(target),
        enemy,
        units,
    };
    let seed = u64::from(view.turn);
    let mut arena = Arena::from_view(view, &theater, seed, profile.arena_window);
    let center = arena.to_arena(city.pos)?;
    block_bystanders(view, &mut arena);
    if theater
        .units
        .iter()
        .any(|id| !arena.state.units.contains_key(id))
    {
        return None;
    }
    // A non-member's real route is private to the player. Keep its blocking
    // position but never rely on it advancing in a simulated continuation.
    for u in arena
        .state
        .units
        .values_mut()
        .filter(|u| u.owner == me && !theater.units.contains(&u.id))
    {
        u.goto = None;
        u.path.clear();
        u.standing_order = None;
        u.attack_target = None;
    }
    // The submitted view still carries movement spent last turn. Core resets
    // movement before applying this turn's orders, including ranged attacks.
    legatum_core::rules::units::reset_turn(&mut arena.state);
    let liberate = !defend && legatum_core::forecast::returns_home(view, city);
    if liberate || defend {
        arena.state.cities.get_mut(&target)?.occupied_from = city.occupied_from;
    }
    if let Some(legal) = city.occupied_from.filter(|_| defend || liberate) {
        let n = arena.state.map.len();
        let owner = arena.state.player_mut(legal);
        if !owner.alive {
            owner.alive = true;
            owner.explored = legatum_core::bitset::BitSet::new(n);
        }
    }
    if (defend || liberate) && !view.diplomacy.legacy {
        arena.state.diplomacy = Some(relations_only(&arena.state, &view.diplomacy.relations));
    }
    let public = legatum_core::tactical_public_view(&arena.state);
    let local = legatum_core::tactical_view(&arena.state, me, &public);
    let foes = precompute_foes(&arena.state, &public, me, &theater, seed, profile);
    let fixed_orders: Vec<_> = fixed
        .iter()
        .filter(|o| {
            order_unit(o).is_some_and(|id| {
                arena.state.units.get(&id).is_some_and(|u| u.owner == me) && !members.contains(&id)
            })
        })
        .filter_map(|o| arena.fight_order_in(o))
        .collect();
    let mut rollouts = Rollouts {
        arena: &arena.state,
        scratch: None,
        my_orders: vec![],
        me,
        theater: &theater,
        center_arena: center,
        base_other: &fixed_orders,
        foes: &foes,
        active_modes: vec![],
        value_ctx: None,
        preservation: PreservationWeights {
            own_loss_pct: 120,
            veteran_value_pct: 10,
        },
        profile,
        peace_teams: &BTreeSet::new(),
        air_policies: &[],
        known: vec![],
        cont_tt: ContTable::new(false),
    };
    let base = tactical_orders_for_roster(
        &arena.state,
        me,
        (!defend).then_some(target),
        true,
        false,
        Some(&theater.units),
    );
    let initial: Vec<_> = theater
        .units
        .iter()
        .map(|&unit| {
            base.iter()
                .find(|o| order_unit(o) == Some(unit))
                .cloned()
                .unwrap_or(Order::SkipUnit { unit })
        })
        .collect();
    let mut options = squad_restarts(
        &arena,
        &local,
        view,
        &theater,
        &initial,
        &BTreeSet::new(),
        &BTreeSet::new(),
        profile,
        &BTreeSet::new(),
    );
    if !defend {
        let direct = theater
            .units
            .iter()
            .enumerate()
            .map(|(i, &unit)| {
                if forecast_attack_mode_quiet(&local, unit, center, AttackMode::Ranged).is_some() {
                    Order::RangedAttack {
                        unit,
                        target: center,
                    }
                } else if data::attacks_in_melee(arena.state.units[&unit].kind) {
                    Order::MoveUnit { unit, to: center }
                } else {
                    initial[i].clone()
                }
            })
            .collect::<Vec<_>>();
        // Compare committing the melee line now with softening the city first.
        let bombard: Vec<_> = direct
            .iter()
            .map(|o| match *o {
                Order::MoveUnit { unit, to } if to == center => Order::SkipUnit { unit },
                _ => o.clone(),
            })
            .collect();
        if !options.iter().any(|(_, os)| *os == bombard) {
            options.push(("bombard", bombard));
        }
        if !options.iter().any(|(_, os)| *os == direct) {
            options.push(("direct", direct))
        }
    }
    // The locked guard is outside the roster, so the member loss budget
    // alone cannot recognise a lethal volley against the occupation.
    let needs_relief = defend
        && city.occupation_lock.is_some()
        && view.units.iter().any(|u| {
            u.owner == me
                && u.pos == city.pos
                && u.occupation_lock.is_some()
                && legatum_core::forecast::visible_volley_kills(view, city, u)
        });
    if defend && city.occupation_lock.is_some() {
        for (i, &unit) in theater.units.iter().enumerate() {
            if arena.state.units[&unit].pos.distance(center)
                <= local.units.iter().find(|u| u.id == unit)?.max_moves
            {
                let mut relief = initial.clone();
                relief[i] = Order::MoveUnit { unit, to: center };
                options.push(("relief", relief));
            }
        }
    }
    // Normal's usual approach can find a better crossing than the fast continuation.
    // Ask only about the local battle, without any unrelated friendly army.
    let mut squad_view = local.clone();
    squad_view
        .cities
        .retain(|c| c.id == target || c.owner == me);
    // Keep bystanders on the board as blockers. Only the roster's orders
    // are candidates and the continuation cannot command bystanders.
    let normal =
        ScriptedBrain::with_difficulty(view.faction_of(me), seed, me, AiDifficulty::Normal)
            .tactical_orders(&squad_view, (!defend).then_some(target));
    let approach: Vec<_> = theater
        .units
        .iter()
        .map(
            |&unit| match normal.iter().find(|o| order_unit(o) == Some(unit)) {
                Some(o @ Order::MoveUnitPath { .. }) => o.clone(),
                Some(o @ (Order::MoveUnit { .. } | Order::RangedAttack { .. })) => o.clone(),
                _ => Order::SkipUnit { unit },
            },
        )
        .collect();
    if !options.iter().any(|(_, os)| *os == approach) {
        options.push(("approach", approach))
    }
    let mut best = None;
    let mut alternatives = 0;
    let mut tried = Vec::new();
    for (name, mut orders) in options {
        let rests: Vec<_> = orders
            .iter()
            .filter_map(|o| match *o {
                Order::SkipUnit { unit } | Order::SleepUnit { unit, .. } => Some(unit),
                _ => None,
            })
            .collect();
        let mut claimed = reserved.clone();
        for o in &mut orders {
            // The local reconstruction can see remembered defenders. Never fire
            // into fog or discard the other members' legal actions for that shot.
            if let Order::RangedAttack { unit, target } = *o
                && (!view
                    .tile(arena.to_real(target))
                    .is_some_and(|tile| tile.visible)
                    || (target == center && !city.visible))
            {
                *o = Order::SkipUnit { unit };
            }
            if let Order::SleepUnit { unit, .. } = *o {
                *o = Order::SkipUnit { unit };
            }
            if let Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. } = *o {
                *o = turn_move(view, &arena, o, unit, target, &mut claimed)
                    .unwrap_or(Order::SkipUnit { unit });
            }
        }
        if !defend && orders.iter().all(|o| matches!(o, Order::SkipUnit { .. })) {
            continue;
        }
        if needs_relief
            && !orders.iter().any(|o| {
                matches!(o,
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } if *to == center)
            })
        {
            continue;
        }
        let legal = |o: &Order| {
            let Some(unit) = order_unit(o) else {
                return false;
            };
            if !theater.units.contains(&unit) {
                return false;
            }
            let u = &arena.state.units[&unit];
            let to = match *o {
                Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
                    let real = arena.to_real(to);
                    if (to != center
                        && view
                            .units
                            .iter()
                            .any(|e| e.pos == real && !view.at_war(me, e.owner)))
                        || view
                            .movement_path(me, u.kind, arena.to_real(u.pos), real)
                            .is_none()
                    {
                        return false;
                    }
                    to
                }
                Order::RangedAttack { target, .. } => {
                    let real = arena.to_real(target);
                    if !view.tile(real).is_some_and(|t| t.visible)
                        || forecast_attack_mode_quiet(view, unit, real, AttackMode::Ranged)
                            .is_none()
                    {
                        return false;
                    }
                    target
                }
                Order::SkipUnit { .. } => return true,
                _ => return false,
            };
            !arena
                .state
                .cities
                .values()
                .any(|c| c.id != target && c.owner != me && c.pos == to)
        };
        if !orders.iter().all(legal) || tried.contains(&(orders.clone(), rests.clone())) {
            continue;
        }
        tried.push((orders.clone(), rests.clone()));
        alternatives += 1;
        let mut losses = (usize::MAX, 0);
        let mut turns = Some(0);
        let mut score = 0;
        let mut wins = 0;
        let mut safe = true;
        for mode in 0..3 {
            let mut decided = None;
            score += rollouts
                .play_inner(&orders, mode, seed, Some(&mut decided))
                .0;
            let end = rollouts.scratch.as_ref()?;
            let held = match end.cities.get(&target) {
                Some(c) => c.owner == me || (liberate && Some(c.owner) == city.occupied_from),
                None => !defend && legatum_core::forecast::sacks_city(view, city),
            };
            let exposed = !liberate
                && end.cities.get(&target).is_some_and(|c| {
                    c.owner == me
                        && c.occupied_from.is_some()
                        && !end
                            .units_at(c.pos)
                            .any(|u| u.owner == me && is_military(u.kind))
                });
            if !defend && decided.is_some() && (!held || exposed) {
                safe = false;
                break;
            }
            if defend && held {
                decided = Some(profile.horizon)
            }
            wins += i32::from(held);
            let alive = theater.units.iter().filter_map(|id| end.units.get(id));
            let lost = theater.units.len() - alive.clone().count();
            losses = (losses.0.min(lost), losses.1.max(lost));
            turns = turns.zip(decided).map(|(a, b)| a.max(b));
            // At the ceiling, continue only for a safe finish in every reply.
            if (casualties > 0 && casualties == budget && !held)
                || lost + casualties > budget
                || (defend && !held)
                || (!defend
                    && !held
                    && !incoming_captor
                    && !alive.clone().any(|u| data::attacks_in_melee(u.kind)))
            {
                safe = false;
                break;
            }
        }
        let rank = (
            wins,
            std::cmp::Reverse(losses.1),
            std::cmp::Reverse(turns.unwrap_or(4)),
            score,
            rests.len(),
        );
        if safe && best.as_ref().is_none_or(|(r, _)| rank > *r) {
            best = Some((
                rank,
                Plan {
                    rests,
                    orders: orders
                        .iter()
                        .map(|o| match o {
                            Order::MoveUnitPath {
                                unit,
                                to,
                                path,
                                stop_on_block,
                            } => Order::MoveUnitPath {
                                unit: *unit,
                                to: arena.to_real(*to),
                                path: path.iter().map(|&h| arena.to_real(h)).collect(),
                                stop_on_block: *stop_on_block,
                            },
                            _ => arena.order_out(o),
                        })
                        .collect(),
                    alternatives: 0,
                    losses: Some(losses),
                    turns,
                    tactic: name,
                },
            ));
        }
    }
    let (_, mut chosen) = best?;
    if !city.visible || !view.tile(city.pos).is_some_and(|tile| tile.visible) {
        chosen.turns = None;
        chosen.losses = None;
    }
    chosen.orders.extend(march);
    chosen.alternatives = alternatives;
    Some(chosen)
}

/// Keep Normal's chosen crossing and end this order within the current turn.
/// A coordinated attack can target the same defender, an empty tile cannot
/// receive two members. Check passage and occupancy on the original view.
fn turn_move(
    view: &PlayerView,
    arena: &Arena,
    o: &Order,
    unit: UnitId,
    target: CityId,
    claimed: &mut BTreeSet<Hex>,
) -> Option<Order> {
    let u = view.units.iter().find(|u| u.id == unit)?;
    let path = match o {
        Order::MoveUnitPath { path, .. } => path.iter().map(|&h| arena.to_real(h)).collect(),
        Order::MoveUnit { to, .. } => {
            view.movement_path(view.me, u.kind, u.pos, arena.to_real(*to))?
        }
        _ => return None,
    };
    let mut from = u.pos;
    let mut left = u.max_moves;
    let mut steps = Vec::new();
    let mut last = None;
    for to in path {
        if left <= 0 || from.distance(to) != 1 || !view.can_step_borders(view.me, u.kind, from, to)
        {
            break;
        }
        let Some(cost) = view.unit_step_cost_from(u, from, to) else {
            break;
        };
        if left < cost && from != u.pos {
            break;
        }
        let occupant = view.units.iter().find(|e| e.pos == to);
        let city = view.cities.iter().find(|c| c.pos == to);
        // A guard at Peace with us steps aside from an enemy city we storm.
        if occupant.is_some_and(|e| e.owner != view.me && !view.at_war(view.me, e.owner))
            && !city.is_some_and(|c| view.at_war(view.me, c.owner))
        {
            break;
        }
        let attack = occupant.is_some_and(|e| view.at_war(view.me, e.owner))
            || city.is_some_and(|c| view.at_war(view.me, c.owner));
        if attack && !data::attacks_in_melee(u.kind) {
            break;
        }
        if foreign_city(view, to, target) {
            break;
        }
        steps.push(arena.to_arena(to)?);
        if attack
            || (!claimed.contains(&to)
                && city.is_some_and(|c| {
                    c.id == target && c.owner == view.me && c.occupation_lock.is_some()
                }))
            || (occupant.is_none() && !claimed.contains(&to))
        {
            last = Some((steps.len(), to, attack));
        }
        if attack {
            break;
        }
        left -= cost;
        from = to;
    }
    let (length, to, attack) = last?;
    if !attack {
        claimed.insert(to);
    }
    steps.truncate(length);
    let to = arena.to_arena(to)?;
    if length == 1 || matches!(o, Order::MoveUnit { .. }) {
        Some(Order::MoveUnit { unit, to })
    } else {
        Some(Order::MoveUnitPath {
            unit,
            to,
            path: steps,
            stop_on_block: false,
        })
    }
}

fn block_bystanders(view: &PlayerView, arena: &mut Arena) {
    let me = view.me;
    // Other seats never move on our behalf. Block their occupied tiles even
    // on open ground where the general tactical arena would omit them.
    for e in view
        .units
        .iter()
        .filter(|e| e.owner != me && !view.at_war(me, e.owner) && !data::is_aircraft(e.kind))
    {
        if let Some(at) = arena.to_arena(e.pos)
            && arena.state.city_at(at).is_none()
        {
            arena.state.map.get_mut(at).expect("in arena").terrain = Terrain::Ocean;
        }
    }
}

fn foreign_city(view: &PlayerView, to: Hex, target: CityId) -> bool {
    view.cities
        .iter()
        .any(|c| c.pos == to && c.id != target && !view.same_team(view.me, c.owner))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder};
    use legatum_core::{
        Faction,
        diplomacy::{DiplomacyState, RelationState},
    };
    const FRIEND: PlayerId = PlayerId(1);
    const THIRD: PlayerId = PlayerId(3);
    const CITY: CityId = CityId(1);
    const SOLDIER: UnitId = UnitId(10);

    fn peace_with_third(v: &mut PlayerView) {
        let mut d = DiplomacyState::new(v.players.iter().map(|p| p.team));
        for r in &mut d.relations {
            if r.a == v.team_of(ENEMY) || r.b == v.team_of(ENEMY) {
                r.state = RelationState::War
            }
        }
        v.diplomacy.legacy = false;
        v.diplomacy.relations = d.relations;
    }

    #[test]
    fn manual_attack_leaves_the_same_defender_open_to_campaign_melee() {
        let at = Hex::new(6, 6);
        let v = ViewBuilder::new(20, 16)
            .city(1, ENEMY, at, 2)
            .unit(10, ME, UnitKind::Spearman, at.neighbor(0))
            .unit(11, ME, UnitKind::Spearman, at.neighbor(1))
            .build();
        let theater = Theater {
            kind: TheaterKind::Attack,
            center: at,
            city: Some(CITY),
            enemy: ENEMY,
            units: vec![SOLDIER],
        };
        let arena = Arena::from_view(&v, &theater, 1, 6);
        // The player has already sent unit 11 to attack the city.
        let mut claimed = BTreeSet::from([at]);
        let attack = Order::MoveUnit {
            unit: SOLDIER,
            to: arena.to_arena(at).unwrap(),
        };
        assert_eq!(
            turn_move(&v, &arena, &attack, SOLDIER, CITY, &mut claimed),
            Some(attack)
        );
        let empty = at.neighbor(0).neighbor(0);
        claimed.insert(empty);
        let march = Order::MoveUnit {
            unit: SOLDIER,
            to: arena.to_arena(empty).unwrap(),
        };
        assert!(turn_move(&v, &arena, &march, SOLDIER, CITY, &mut claimed).is_none());
    }

    #[test]
    fn march_preserves_a_detour_and_avoids_foreign_cities() {
        let start = Hex::new(4, 6);
        let mut v = ViewBuilder::new(26, 16)
            .city(1, ENEMY, Hex::new(14, 6), 3)
            .city(2, THIRD, Hex::new(6, 6), 2)
            .unit(10, ME, UnitKind::Spearman, start)
            .unit(11, FRIEND, UnitKind::Spearman, Hex::new(5, 6))
            .build();
        peace_with_third(&mut v);
        let p = plan(&v, CITY, &[SOLDIER], 0).unwrap();
        let Order::MoveUnitPath { to, path, .. } = &p.orders[0] else {
            panic!("{:?}", p.orders)
        };
        assert_eq!(path.last(), Some(to));
        assert!(!path.contains(&v.units[1].pos));
        assert!(!path.contains(&v.cities[1].pos));
        v.cities[1].owner = ENEMY;
        assert_eq!(plan(&v, CITY, &[SOLDIER], 0).unwrap().orders, p.orders);
    }

    #[test]
    fn teammate_blocks_open_land_but_cannot_make_city_impassable() {
        let at = Hex::new(6, 6);
        let v = ViewBuilder::new(20, 16)
            .city(1, ME, at, 2)
            .unit(10, ME, UnitKind::Archer, at.neighbor(0))
            .unit(11, FRIEND, UnitKind::Spearman, at)
            .unit(12, FRIEND, UnitKind::Spearman, at.neighbor(1))
            .unit(13, ENEMY, UnitKind::Spearman, at.neighbor(3))
            .build();
        let theater = Theater {
            kind: TheaterKind::Defend,
            center: at,
            city: Some(CITY),
            enemy: ENEMY,
            units: vec![SOLDIER],
        };
        let mut arena = Arena::from_view(&v, &theater, 1, 6);
        block_bystanders(&v, &mut arena);
        let center = arena.to_arena(at).unwrap();
        assert!(arena.state.map.get(center).unwrap().terrain.is_land());
        assert_eq!(
            arena
                .state
                .map
                .get(arena.to_arena(at.neighbor(1)).unwrap())
                .unwrap()
                .terrain,
            Terrain::Ocean
        );
        let foe = arena.to_arena(at.neighbor(3)).unwrap();
        let order = Order::MoveUnit {
            unit: SOLDIER,
            to: foe,
        };
        let moved = turn_move(&v, &arena, &order, SOLDIER, CITY, &mut BTreeSet::new());
        assert!(
            !matches!(moved,Some(Order::MoveUnit{to,..}|Order::MoveUnitPath{to,..}) if to==foe)
        );
    }

    #[test]
    fn third_army_requires_a_decision() {
        let at = Hex::new(6, 6);
        let v = ViewBuilder::new(20, 16)
            .city(1, ENEMY, at, 2)
            .unit(10, ME, UnitKind::Spearman, at.neighbor(0))
            .unit(11, THIRD, UnitKind::Spearman, at.neighbor(1))
            .build();
        assert!(plan(&v, CITY, &[SOLDIER], 0).is_none());
    }

    #[test]
    fn liberation_is_a_success_even_for_celts() {
        let at = Hex::new(6, 6);
        for owner in [FRIEND, THIRD] {
            let mut v = ViewBuilder::new(20, 16)
                .faction(Faction::Celts)
                .city(1, ENEMY, at, 2)
                .unit(10, ME, UnitKind::Spearman, at.neighbor(0))
                .build();
            peace_with_third(&mut v);
            v.cities[0].occupied_from = Some(owner);
            v.cities[0].hp = 0;
            assert!(legatum_core::forecast::returns_home(&v, &v.cities[0]));
            assert!(!legatum_core::forecast::sacks_city(&v, &v.cities[0]));
            let p = plan(&v, CITY, &[SOLDIER], 0).expect("liberation");
            assert_eq!(p.turns, Some(1));
            assert_eq!(p.losses, Some((0, 0)));
        }
    }

    #[test]
    fn a_guard_at_peace_with_us_does_not_hold_the_target() {
        let at = Hex::new(6, 6);
        for start in [at.neighbor(0), at.neighbor(0).neighbor(0).neighbor(0)] {
            let mut v = ViewBuilder::new(20, 16)
                .city(1, ENEMY, at, 2)
                .unit(10, ME, UnitKind::Spearman, start)
                .unit(11, THIRD, UnitKind::Spearman, at)
                .build();
            assert!(
                plan(&v, CITY, &[SOLDIER], 0).is_none(),
                "a third army at War"
            );
            assert!(crate::analysis::defends_city(&v, &v.units[1], &v.cities[0]));
            peace_with_third(&mut v);
            v.cities[0].hp = 0;
            assert!(!crate::analysis::defends_city(
                &v,
                &v.units[1],
                &v.cities[0]
            ));
            let p = plan(&v, CITY, &[SOLDIER], 0).expect("a plan");
            assert!(
                matches!(
                    p.orders[0],
                    Order::MoveUnit { .. } | Order::MoveUnitPath { .. }
                ),
                "{:?}",
                p.orders
            );
        }
    }

    #[test]
    fn relief_replaces_a_dying_garrison_and_a_lone_exposed_captor_is_refused() {
        let at = Hex::new(6, 6);
        let mut v = ViewBuilder::new(20, 16)
            .city(1, ME, at, 2)
            .unit(10, ME, UnitKind::Spearman, at.neighbor(0))
            .unit_hp(11, ME, UnitKind::Archer, at, 1)
            .unit(12, ENEMY, UnitKind::Archer, at.neighbor(3))
            .build();
        v.cities[0].hp = 0;
        v.cities[0].occupied_from = Some(ENEMY);
        v.cities[0].occupation_lock = Some(ENEMY);
        v.units[1].occupation_lock = Some(ENEMY);
        let p = plan(&v, CITY, &[SOLDIER], 0).expect("send relief");
        assert!(
            p.orders.contains(&Order::MoveUnit {
                unit: SOLDIER,
                to: at
            }),
            "{p:?}"
        );
        let mut exposed = ViewBuilder::new(20, 16)
            .city(1, ENEMY, at, 2)
            .unit_hp(10, ME, UnitKind::Spearman, at.neighbor(0), 1)
            .unit(12, ENEMY, UnitKind::Archer, at.neighbor(3).neighbor(3))
            .build();
        exposed.cities[0].hp = 0;
        assert!(plan(&exposed, CITY, &[SOLDIER], 0).is_none());
    }
}
