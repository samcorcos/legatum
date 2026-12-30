//! Fixed-force city objectives for the combat lab. No strategic or economic orders.
use super::*;

#[derive(Debug)]
pub struct Plan {
    pub orders: Vec<Order>,
    pub alternatives: usize,
    pub losses: (usize, usize),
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
    let profile = TacticsProfile::from_depth_and_air(1, false);
    let mut units: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == me && members.contains(&u.id) && is_combat_unit(u.kind))
        .map(|u| u.id)
        .collect();
    units.sort();
    if units.is_empty() || units.len() > profile.max_theater_units || units.len() != members.len() {
        return None;
    }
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
    let arena = Arena::from_view(view, &theater, seed, profile.arena_window);
    let center = arena.to_arena(city.pos)?;
    if theater
        .units
        .iter()
        .any(|id| !arena.state.units.contains_key(id))
    {
        return None;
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
    let base =
        fast_tactical_orders_state_deep(&arena.state, me, (!defend).then_some(target), false);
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
            .map(|&unit| {
                if forecast_attack_mode_quiet(&local, unit, center, AttackMode::Ranged).is_some() {
                    Order::RangedAttack {
                        unit,
                        target: center,
                    }
                } else {
                    Order::MoveUnit { unit, to: center }
                }
            })
            .collect::<Vec<_>>();
        if !options.iter().any(|(_, os)| *os == direct) {
            options.push(("direct", direct))
        }
    }
    let mut best = None;
    let mut alternatives = 0;
    for (name, orders) in options {
        if orders.iter().any(|o| {
            !arena.shot_ok_for(view, o, true)
                || !matches!(
                    o,
                    Order::MoveUnit { .. } | Order::RangedAttack { .. } | Order::SkipUnit { .. }
                )
        }) {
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
            let held = end.cities.get(&target).is_some_and(|c| c.owner == me);
            wins += i32::from(held);
            let alive = theater.units.iter().filter_map(|id| end.units.get(id));
            let lost = members.len() - alive.clone().count();
            losses = (losses.0.min(lost), losses.1.max(lost));
            turns = turns.zip(decided).map(|(a, b)| a.max(b));
            if lost * 3 > members.len()
                || (defend && !held)
                || (!defend
                    && !held
                    && !alive.clone().any(|u| data::unit_stats(u.kind).ranged == 0))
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
                    losses,
                    turns,
                    tactic: name,
                },
            ));
        }
    }
    let (_, mut chosen) = best?;
    chosen.alternatives = alternatives;
    Some(chosen)
}
