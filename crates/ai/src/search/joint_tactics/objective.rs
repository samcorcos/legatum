//! Fixed-force city objectives for the combat lab. No strategic or economic orders.
use super::*;

#[derive(Debug)]
pub struct Plan {
    pub orders: Vec<Order>,
    pub alternatives: usize,
    pub losses: Option<(usize, usize)>,
    pub turns: Option<u32>,
    pub tactic: &'static str,
}

/// Compare the same squad restarts as Hard, but only for the named city and roster.
/// None hands control back before a dangerous or unsupported engagement.
pub fn plan(view: &PlayerView, target: CityId, members: &[UnitId]) -> Option<Plan> {
    let me = view.me;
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
        || view.units.iter().any(|u| {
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
    let mut reserved = BTreeSet::new();
    for id in units {
        let u = view.units.iter().find(|u| u.id == id)?;
        if u.pos.distance(city.pos) <= profile.arena_window && (defend || city.visible) {
            local_ids.push(id);
            continue;
        }
        let path = view.movement_path(me, u.kind, u.pos, city.pos)?;
        let mut from = u.pos;
        let mut left = u.max_moves;
        let mut destination = None;
        for to in path {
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
                destination = Some(to);
            }
        }
        if let Some(to) = destination {
            reserved.insert(to);
            march.push(Order::MoveUnit { unit: id, to });
        } else {
            march.push(Order::SkipUnit { unit: id });
        }
    }
    if local_ids.is_empty() {
        if !march.iter().any(|o| matches!(o, Order::MoveUnit { .. })) {
            return None;
        }
        return Some(Plan {
            orders: march,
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
    let public = legatum_core::tactical_public_view(&arena.state);
    let local = legatum_core::tactical_view(&arena.state, me, &public);
    let foes = precompute_foes(&arena.state, &public, me, &theater, seed, profile);
    let mut rollouts = Rollouts {
        arena: &arena.state,
        scratch: None,
        my_orders: vec![],
        me,
        theater: &theater,
        center_arena: center,
        base_other: &[],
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
    if defend && city.occupation_lock.is_some() {
        for (i, &unit) in theater.units.iter().enumerate() {
            if arena.state.units[&unit].pos.distance(center) == 1 {
                let mut relief = initial.clone();
                relief[i] = Order::MoveUnit { unit, to: center };
                options.push(("relief", relief));
            }
        }
    }
    // Hard's normal approach can find a better crossing than the fast continuation.
    // Ask only about the local battle, without any unrelated friendly army.
    let mut squad_view = local.clone();
    squad_view
        .units
        .retain(|u| u.owner != me || theater.units.contains(&u.id));
    let hard = ScriptedBrain::with_difficulty(view.faction_of(me), seed, me, AiDifficulty::Hard)
        .tactical_orders(&squad_view, (!defend).then_some(target));
    let approach: Vec<_> = theater
        .units
        .iter()
        .map(
            |&unit| match hard.iter().find(|o| order_unit(o) == Some(unit)) {
                Some(Order::MoveUnitPath { to, .. }) => Order::MoveUnit { unit, to: *to },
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
    for (name, mut orders) in options {
        for o in &mut orders {
            if let Order::SleepUnit { unit, .. } = *o {
                *o = Order::SkipUnit { unit }
            }
        }
        if !defend && orders.iter().all(|o| matches!(o, Order::SkipUnit { .. })) {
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
                Order::MoveUnit { to, .. } => {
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
        if !orders.iter().all(legal) {
            continue;
        }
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
            if !defend && decided.is_some() && !held {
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
            if lost * 3 > theater.units.len()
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
        );
        if safe && best.as_ref().is_none_or(|(r, _)| rank > *r) {
            best = Some((
                rank,
                Plan {
                    orders: orders.iter().map(|o| arena.order_out(o)).collect(),
                    alternatives: 0,
                    losses: Some(losses),
                    turns,
                    tactic: name,
                },
            ));
        }
    }
    let (_, mut chosen) = best?;
    chosen.orders.extend(march);
    chosen.alternatives = alternatives;
    Some(chosen)
}
