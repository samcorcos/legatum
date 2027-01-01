//! The army of a player's war goal (Beta, #4845). The AI empires' own army planner and tactical
//! look-ahead, told which city to take. It plans nothing but the army: no building, spending,
//! promotions, diplomacy or aircraft. It keeps no memory, so a preview from the same view gives
//! the same orders as the host.
use crate::{ScriptedBrain, scripted::Planner, search::SearchConfig};
use legatum_core::{
    AiDifficulty, CityId, Order, PlayerView, UnitId, campaigns,
    rules::units::order_unit,
    view::{CityView, UnitView},
};
use std::collections::BTreeSet;

thread_local! { pub static OPT: std::cell::Cell<u32> = const { std::cell::Cell::new(34244) }; } // DEV

#[derive(Clone, Debug, Default)]
pub struct ArmyGoal {
    /// The city to attack now. None: hold.
    pub target: Option<CityId>,
    /// Enemy cities the army may enter or fire on.
    pub open: BTreeSet<CityId>,
}

/// Look-ahead over the army's own fights only.
fn tactics() -> SearchConfig {
    SearchConfig {
        joint_tactics_depth: SearchConfig::LIVE_NORMAL_JOINT_TACTICS_DEPTH,
        ..SearchConfig::experimental_tactics()
    }
}

/// One order for each unit of `army`. Units with an order in `fixed` keep it.
pub fn army_orders(
    view: &PlayerView,
    army: &BTreeSet<UnitId>,
    goal: ArmyGoal,
    fixed: &[Order],
) -> Vec<Order> {
    let mut v = view.clone();
    for u in v.units.iter_mut().filter(|u| u.owner == view.me) {
        // A promotion or a pillage is the player's choice, so the plan must not count on one.
        u.promotion_choices = None;
        u.pillage = None;
    }
    let mut brain =
        ScriptedBrain::with_difficulty(v.faction_of(v.me), 0, v.me, AiDifficulty::Normal)
            .with_search(tactics());
    brain.allocation.protected_units = v
        .units
        .iter()
        .filter(|u| u.owner == v.me && !army.contains(&u.id))
        .map(|u| u.id)
        .collect();
    let opt = OPT.get();
    // DEV: secure what we took before attacking the next city.
    let insecure = opt & 65536 != 0
        && v.cities.iter().any(|c| {
            c.owner == v.me
                && c.occupied_from.is_some()
                && (campaigns::threat(&v, c.pos)
                    || v.units
                        .iter()
                        .any(|u| u.owner == v.me && u.pos == c.pos && u.hp < 50))
        });
    let target = goal.target.filter(|_| !insecure);
    // DEV: units that stay beside a captured city as its relief.
    let mut escorts: std::collections::BTreeMap<UnitId, legatum_core::Hex> = Default::default();
    if opt & 2 != 0 {
        for c in v.cities.iter().filter(|c| c.owner == v.me) {
            let locked = v
                .units
                .iter()
                .any(|u| u.owner == v.me && u.pos == c.pos && u.occupation_lock.is_some());
            let near_foe = v
                .units
                .iter()
                .any(|e| e.owner != v.me && v.at_war(v.me, e.owner) && e.pos.distance(c.pos) <= 5);
            if !locked || !near_foe {
                continue;
            }
            if let Some(u) = v
                .units
                .iter()
                .filter(|u| {
                    army.contains(&u.id)
                        && !escorts.contains_key(&u.id)
                        && u.pos.distance(c.pos) <= 3
                        && !v.cities.iter().any(|o| o.owner == v.me && o.pos == u.pos)
                })
                .min_by_key(|u| (u.pos.distance(c.pos), -u.hp, u.id))
            {
                escorts.insert(u.id, c.pos);
            }
        }
    }
    // DEV: relief for every occupied city near the enemy, swapped in when the garrison is hurt.
    let mut relief: Vec<Order> = Vec::new();
    if opt & (512 | 2048) != 0 {
        for c in v.cities.iter().filter(|c| c.owner == v.me) {
            let Some(guard) = v
                .units
                .iter()
                .find(|u| u.owner == v.me && u.pos == c.pos && u.occupation_lock.is_some())
            else {
                continue;
            };
            let front = v
                .cities
                .iter()
                .any(|e| e.owner != v.me && v.at_war(v.me, e.owner) && e.pos.distance(c.pos) <= 8);
            if !front {
                continue;
            }
            let reach = |u: &UnitView| {
                v.movement_path(v.me, u.kind, u.pos, c.pos)
                    .map(|p| p.len() as i32)
            };
            let Some((u, steps)) = v
                .units
                .iter()
                .filter(|u| {
                    army.contains(&u.id)
                        && u.hp >= 60
                        && !escorts.contains_key(&u.id)
                        && u.pos.distance(c.pos) <= 4
                        && !v.cities.iter().any(|o| o.owner == v.me && o.pos == u.pos)
                })
                .filter_map(|u| Some((u, reach(u)?)))
                .min_by_key(|(u, n)| (*n, -u.hp, u.id))
            else {
                continue;
            };
            let hurt = guard.hp <= 60 && u.hp >= guard.hp + 20;
            if opt & 512 == 0 && !hurt && target.is_some() {
                continue;
            }
            escorts.insert(u.id, c.pos);
            if hurt || steps > 1 {
                relief.push(Order::MoveUnit {
                    unit: u.id,
                    to: c.pos,
                });
            }
        }
    }
    let mut fixed = fixed.to_vec();
    let mut assault: Vec<Order> = Vec::new();
    if opt & 1 != 0
        && let Some(city) = target.and_then(|t| v.cities.iter().find(|c| c.id == t))
    {
        let threatened: Vec<_> = v
            .cities
            .iter()
            .filter(|c| c.owner == v.me && campaigns::threat(&v, c.pos))
            .map(|c| c.pos)
            .collect();
        let keep = if opt & 8 != 0 { 2 } else { 0 };
        let mut group: Vec<_> = v
            .units
            .iter()
            .filter(|u| {
                army.contains(&u.id)
                    && !escorts.contains_key(&u.id)
                    && u.pos.distance(city.pos) <= 14
                    && !threatened.iter().any(|c| u.pos.distance(*c) <= keep)
            })
            .collect();
        group.sort_by_key(|u| (u.pos.distance(city.pos), u.id));
        group.truncate(campaigns::MAX_MEMBERS);
        let ids: Vec<_> = group.iter().map(|u| u.id).collect();
        use crate::search::joint_tactics::objective;
        let was = objective::RELAXED.replace(true);
        if let Some(plan) = objective::plan_with_orders(&v, city.id, &ids, 0, ids.len(), &fixed) {
            brain.allocation.protected_units.extend(ids);
            assault = plan.orders;
            if opt & 32 != 0 && strong(&v, city, &group) {
                for o in storm(&v, city, &group) {
                    let id = order_unit(&o);
                    if let Some(old) = assault
                        .iter_mut()
                        .find(|a| order_unit(a) == id && matches!(a, Order::SkipUnit { .. }))
                    {
                        *old = o;
                    }
                }
            }
        } else if opt & 16 != 0 && strong(&v, city, &group) {
            brain.allocation.protected_units.extend(ids);
            assault = storm(&v, city, &group);
        }
        fixed.extend(assault.iter().cloned());
        objective::RELAXED.set(was);
    }
    let fixed = &fixed[..];
    brain.goal = Some(goal);
    let goal = brain.goal.as_ref().expect("just set");
    let planner = |orders: Vec<Order>| {
        let mut p = Planner::new(&v, brain.knobs, brain.faction, brain.seed);
        p.difficulty = brain.difficulty;
        p.decisions = brain.planner_decisions();
        p.allocation = brain.allocation.clone();
        let _ = p.conquest_city.set(target);
        let strike = p.choose_strike().filter(|s| Some(s.city) == target);
        let _ = p.strike_plan.set(strike);
        if opt & 4 != 0 {
            p.ctx.enemy_cities.retain(|c| goal.open.contains(&c.id));
        }
        p.orders = orders;
        p
    };
    let orders = {
        let mut p = planner(fixed.to_vec());
        p.plan_military();
        p.dedupe_first_steps();
        p.supported_defence_orders();
        p.protect_occupations();
        p.orders
    };
    let (orders, _) = crate::search::joint_tactics::choose(
        &brain,
        brain.search.as_ref().expect("just set"),
        &v,
        orders,
        &brain.allocation,
    );
    let mut given = BTreeSet::new();
    let mut out: Vec<Order> = relief
        .into_iter()
        .chain(assault)
        .chain(orders)
        .filter(|o| allowed(&v, army, goal, o))
        .filter(|o| {
            let Some(c) = order_unit(o).and_then(|u| escorts.get(&u)) else {
                return true;
            };
            match o {
                Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => to.distance(*c) <= 1,
                _ => true,
            }
        })
        .filter(|o| given.insert(order_unit(o)))
        .collect();
    // DEV: fit units the plan leaves waiting near the city join the attack.
    if opt & 64 != 0
        && let Some(city) = target.and_then(|t| v.cities.iter().find(|c| c.id == t))
    {
        let keep = if opt & 8 != 0 { 2 } else { 0 };
        let near: Vec<_> = v
            .units
            .iter()
            .filter(|u| army.contains(&u.id) && u.pos.distance(city.pos) <= 6)
            .collect();
        if strong(&v, city, &near) {
            let idle: Vec<_> = near
                .iter()
                .copied()
                .filter(|u| {
                    u.hp >= if opt & 128 != 0 { 70 } else { 40 }
                        && !escorts.contains_key(&u.id)
                        && !v.cities.iter().any(|c| {
                            c.owner == v.me
                                && u.pos.distance(c.pos) <= keep
                                && campaigns::threat(&v, c.pos)
                        })
                        && !out.iter().any(|o| {
                            order_unit(o) == Some(u.id)
                                && !matches!(o, Order::SkipUnit { .. } | Order::SleepUnit { .. })
                        })
                })
                .collect();
            for o in storm(&v, city, &idle) {
                if allowed(&v, army, goal, &o) {
                    out.retain(|x| order_unit(x) != order_unit(&o));
                    given.insert(order_unit(&o));
                    out.push(o);
                }
            }
        }
    }
    // DEV: idle fit units away from the front march to it.
    if opt & 256 != 0
        && let Some(city) = target.and_then(|t| v.cities.iter().find(|c| c.id == t))
    {
        let mut taken: BTreeSet<_> = v.units.iter().map(|u| u.pos).collect();
        taken.extend(out.iter().filter_map(|o| match o {
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => Some(*to),
            _ => None,
        }));
        let mut far: Vec<_> = v
            .units
            .iter()
            .filter(|u| {
                army.contains(&u.id)
                    && u.hp >= 70
                    && u.pos.distance(city.pos) > if opt & 1024 != 0 { 6 } else { 4 }
                    && u.pos.distance(city.pos) <= 20
                    && !(opt & 32768 != 0
                        && (v.units.iter().any(|e| {
                            e.military && v.at_war(v.me, e.owner) && e.pos.distance(u.pos) <= 6
                        }) || v
                            .cities
                            .iter()
                            .any(|c| v.at_war(v.me, c.owner) && c.pos.distance(u.pos) <= 6)))
                    && !(opt & 8192 != 0
                        && v.cities.iter().any(|c| {
                            u.pos.distance(c.pos) <= 6
                                && (goal.open.contains(&c.id)
                                    || c.occupied_from.is_some() && c.owner == v.me)
                        }))
                    && !escorts.contains_key(&u.id)
                    && !v.cities.iter().any(|c| {
                        c.owner == v.me
                            && (u.pos.distance(c.pos) <= 3 && campaigns::threat(&v, c.pos)
                                || c.pos == u.pos
                                    && v.units.iter().any(|e| {
                                        e.military
                                            && v.at_war(v.me, e.owner)
                                            && e.pos.distance(c.pos) <= 6
                                    }))
                    })
                    && !out.iter().any(|o| {
                        order_unit(o) == Some(u.id)
                            && !matches!(o, Order::SkipUnit { .. } | Order::SleepUnit { .. })
                    })
            })
            .collect();
        far.sort_by_key(|u| (u.pos.distance(city.pos), u.id));
        for u in far {
            let safe =
                |h: &legatum_core::Hex| {
                    opt & 1024 == 0
                        || !v.units.iter().any(|e| {
                            e.military && v.at_war(v.me, e.owner) && e.pos.distance(*h) <= 3
                        }) && !v
                            .cities
                            .iter()
                            .any(|c| v.at_war(v.me, c.owner) && c.pos.distance(*h) <= 3)
                };
            let spot = (if opt & 1024 != 0 { [5, 6] } else { [3, 4] })
                .into_iter()
                .flat_map(|r| city.pos.ring(r))
                .filter(|h| {
                    !taken.contains(h)
                        && safe(h)
                        && v.tile(*h)
                            .and_then(|t| t.terrain)
                            .is_some_and(|t| t.is_land())
                        && !v.cities.iter().any(|c| c.pos == *h)
                })
                .min_by_key(|h| (h.distance(u.pos), h.q, h.r));
            if let Some(to) = spot {
                let o = Order::MoveUnit { unit: u.id, to };
                if v.movement_path(v.me, u.kind, u.pos, to).is_some() && allowed(&v, army, goal, &o)
                {
                    if opt & (1 << 20) != 0 {
                        let home = v
                            .cities
                            .iter()
                            .filter(|c| c.owner == v.me)
                            .map(|c| (c.pos.distance(u.pos), c.name.as_str()))
                            .min();
                        println!(
                            "  MARCH T{} {:?} {:?} hp{} {:?}->{to:?} target {} d{} home {home:?} was {:?}",
                            v.turn,
                            u.id.0,
                            u.kind,
                            u.hp,
                            u.pos,
                            city.name,
                            u.pos.distance(city.pos),
                            out.iter().find(|x| order_unit(x) == Some(u.id))
                        );
                    }
                    taken.insert(to);
                    out.retain(|x| order_unit(x) != Some(u.id));
                    given.insert(Some(u.id));
                    out.push(o);
                }
            }
        }
    }
    // DEV: with nothing to take, idle units gather beside the occupied cities.
    if opt & 16384 != 0 && target.is_none() {
        let front: Vec<_> = v
            .cities
            .iter()
            .filter(|c| {
                c.owner == v.me
                    && c.occupied_from.is_some()
                    && v.cities.iter().any(|e| {
                        e.owner != v.me && v.at_war(v.me, e.owner) && e.pos.distance(c.pos) <= 10
                    })
            })
            .collect();
        let mut taken: BTreeSet<_> = v.units.iter().map(|u| u.pos).collect();
        let mut count: Vec<usize> = front
            .iter()
            .map(|c| {
                v.units
                    .iter()
                    .filter(|u| {
                        army.contains(&u.id) && u.pos != c.pos && u.pos.distance(c.pos) <= 2
                    })
                    .count()
            })
            .collect();
        let mut idle: Vec<_> = v
            .units
            .iter()
            .filter(|u| {
                army.contains(&u.id)
                    && u.hp >= 60
                    && !escorts.contains_key(&u.id)
                    && !front.iter().any(|c| u.pos.distance(c.pos) <= 2)
                    && !v.cities.iter().any(|c| {
                        c.owner == v.me
                            && c.pos.distance(u.pos) <= 3
                            && campaigns::threat(&v, c.pos)
                    })
                    && !out.iter().any(|o| {
                        order_unit(o) == Some(u.id)
                            && !matches!(o, Order::SkipUnit { .. } | Order::SleepUnit { .. })
                    })
            })
            .collect();
        idle.sort_by_key(|u| (front.iter().map(|c| c.pos.distance(u.pos)).min(), u.id));
        for u in idle {
            let Some(i) = (0..front.len())
                .filter(|&i| front[i].pos.distance(u.pos) <= 20)
                .min_by_key(|&i| (count[i], front[i].pos.distance(u.pos), i))
            else {
                continue;
            };
            let spot = [1, 2]
                .into_iter()
                .flat_map(|r| front[i].pos.ring(r))
                .filter(|h| {
                    !taken.contains(h)
                        && v.tile(*h)
                            .and_then(|t| t.terrain)
                            .is_some_and(|t| t.is_land())
                        && !v.cities.iter().any(|c| c.pos == *h)
                        && v.movement_path(v.me, u.kind, u.pos, *h).is_some()
                })
                .min_by_key(|h| (h.distance(front[i].pos), h.distance(u.pos), h.q, h.r));
            if let Some(to) = spot {
                let o = Order::MoveUnit { unit: u.id, to };
                if allowed(&v, army, goal, &o) {
                    taken.insert(to);
                    count[i] += 1;
                    out.retain(|x| order_unit(x) != Some(u.id));
                    given.insert(Some(u.id));
                    out.push(o);
                }
            }
        }
    }
    // Nobody in the army waits for orders.
    out.extend(
        army.iter()
            .filter(|u| !given.contains(&Some(**u)))
            .map(|&unit| Order::SkipUnit { unit }),
    );
    out
}

/// At least twice the strength of the defenders in sight. The city counts as one more, Walls as two.
fn strong(v: &PlayerView, city: &CityView, group: &[&UnitView]) -> bool {
    let power = crate::strength::power;
    let ours: i32 = group
        .iter()
        .filter(|u| u.pos.distance(city.pos) <= 6)
        .map(|u| power(u))
        .sum();
    let foes: Vec<_> = v
        .units
        .iter()
        .filter(|u| u.military && v.at_war(v.me, u.owner) && u.pos.distance(city.pos) <= 3)
        .map(power)
        .collect();
    let one = foes
        .iter()
        .copied()
        .max()
        .unwrap_or(ours / group.len().max(1) as i32);
    ours >= 2 * (foes.iter().sum::<i32>() + one * (1 + i32::from(city.walls)))
}

/// Everyone goes for the city: shooters fire from range, the rest walk in.
fn storm(v: &PlayerView, city: &CityView, group: &[&UnitView]) -> Vec<Order> {
    let terrain = |h| v.tile(h).and_then(|t| t.terrain);
    let clear = |a, b| legatum_core::los::visible(a, b, terrain);
    let mut taken: BTreeSet<_> = v.units.iter().map(|u| u.pos).collect();
    let mut out = Vec::new();
    for u in group {
        if u.ranged == 0 {
            out.push(Order::MoveUnit {
                unit: u.id,
                to: city.pos,
            });
            continue;
        }
        let shot = |at: legatum_core::Hex| {
            u.pos.distance(at) <= u.range
                && v.tile(at).is_some_and(|t| t.visible)
                && clear(u.pos, at)
        };
        let target = if shot(city.pos) {
            Some(city.pos)
        } else {
            v.units
                .iter()
                .filter(|e| e.military && v.at_war(v.me, e.owner) && shot(e.pos))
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
                    && !taken.contains(h)
                    && v.movement_path(v.me, u.kind, u.pos, *h).is_some()
            })
            .min_by_key(|h| (h.distance(u.pos), h.q, h.r))
        {
            taken.insert(to);
            out.push(Order::MoveUnit { unit: u.id, to });
        }
    }
    out
}

/// The army only moves, attacks, holds and fortifies; it leaves cities nobody named alone, and a
/// unit in a threatened city of ours stays there.
fn allowed(v: &PlayerView, army: &BTreeSet<UnitId>, goal: &ArmyGoal, o: &Order) -> bool {
    let Some(u) = order_unit(o)
        .filter(|id| army.contains(id))
        .and_then(|id| v.units.iter().find(|u| u.id == id))
    else {
        return false;
    };
    let closed = |at| {
        v.cities
            .iter()
            .any(|c| c.pos == at && c.owner != v.me && !goal.open.contains(&c.id))
    };
    let guards = || {
        v.cities
            .iter()
            .any(|c| c.owner == v.me && c.pos == u.pos && campaigns::threat(v, c.pos))
    };
    match o {
        // The route may not run through such a city either.
        Order::MoveUnit { to, .. } => {
            !guards()
                && !closed(*to)
                && v.movement_path(v.me, u.kind, u.pos, *to)
                    .is_none_or(|path| !path.iter().any(|h| closed(*h)))
        }
        Order::MoveUnitPath { to, path, .. } => {
            !closed(*to) && !path.iter().any(|h| closed(*h)) && !guards()
        }
        Order::RangedAttack { target, .. } => !closed(*target),
        Order::SkipUnit { .. } | Order::SleepUnit { .. } => true,
        _ => false,
    }
}
