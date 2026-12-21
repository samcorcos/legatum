//! The route a move order is confirmed with, and what may stop it this turn. Mirrors
//! `app/src/path.ts::previewRoute` (with its default options) and `planTurns`.
//!
//! Planning is for the coming turn (full moves plus the road or Coast bonus). Friends that stay
//! put are passed through in one hop, never ended on, as the core resolves it; friends moving
//! out this turn are a tie-break. The 2a subset leaves out the player-only options of the web
//! preview: avoiding known enemy reach (`avoidEnemyReach`, `enemyReach.ts`), friends sure to
//! clear their tile by attacking (`clears`, which needs battle forecasts), and checking an
//! exact waypoint route (`exact`). The danger and risk sentences stay in the UI; this returns
//! the typed risk.

use crate::path::{
    Occupancy, PathStep, TurnStart, ViewCost, arrival_turn, crossing_faults, find_path, path_turns,
    route_around_friends,
};
use crate::plan::pending_unit_order;
use crate::rel::{BorderSteps, at_war, can_enter, relation_with, team_of};
use legatum_core::diplomacy::RelationState;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, Order, UnitId};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Why the previewed route may halt this turn (TS `RouteRisk`): a friend of the same class on
/// a tile it enters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RouteRisk {
    /// The friend's tile on the route.
    pub hex: Hex,
    pub unit: UnitId,
    /// The friend stays put (no order, or attacking from where it stands).
    pub stays: bool,
    /// The friend is off the chosen route; its tile forced a longer route.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub detour: bool,
    /// An earlier unit declared this tile first, rather than occupying it now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reserved: bool,
    /// The earlier unit will still hold its claimed tile this turn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub persistent: bool,
    /// The friend holds the destination and stays: a unit never ends a move on a friend.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub destination: bool,
}

impl RouteRisk {
    fn on(hex: Hex, unit: UnitId, stays: bool) -> Self {
        Self {
            hex,
            unit,
            stays,
            detour: false,
            reserved: false,
            persistent: false,
            destination: false,
        }
    }
}

/// A previewed move (TS `RoutePreview` plus the `planTurns` steps the card and markers use).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RoutePreview {
    /// The route after the unit's tile, or None when it cannot go there.
    pub path: Option<Vec<Hex>>,
    /// Every tile of `path` with the turn the unit enters it (`planTurns`, friends crossed in a
    /// hop excluded from turn ends).
    pub steps: Vec<PathStep>,
    /// The turn the unit arrives (1 = this turn; 0 with no route).
    pub turns: i32,
    /// The destination holds a hostile unit or city: the move is an attack (TS `attacking`).
    pub attack: bool,
    /// The unit stays where it is and attacks the adjacent target (core `attacking_in_place`).
    pub attack_in_place: bool,
    /// What may stop the route this turn, if anything (TS `risk`).
    pub risk: Option<RouteRisk>,
    /// Friends that stay put, passed through in one hop (core `path::hop`).
    pub crossed: Vec<Hex>,
}

impl RoutePreview {
    fn none() -> Self {
        Self {
            path: None,
            steps: Vec::new(),
            turns: 0,
            attack: false,
            attack_in_place: false,
            risk: None,
            crossed: Vec::new(),
        }
    }
}

/// TS `attacksInPlace` (core `attacking_in_place`): a unit whose destination is an adjacent
/// enemy stays to attack.
pub fn attacks_in_place(view: &PlayerView, pos: Hex, military: bool, target: Hex) -> bool {
    if pos.distance(target) != 1 {
        return false;
    }
    view.cities
        .iter()
        .any(|c| c.pos == target && at_war(view, c.owner))
        || view
            .units
            .iter()
            .any(|v| v.pos == target && at_war(view, v.owner) && (v.military || !military))
}

#[derive(Clone, Copy)]
struct Friend<'v> {
    unit: &'v UnitView,
    stays: bool,
}

/// Preview `unit` moving to `to` with this turn's pending `orders` (TS `previewRoute(view,
/// unit.pos, to, orders, unit.id)`).
pub fn preview_route(view: &PlayerView, orders: &[Order], unit: UnitId, to: Hex) -> RoutePreview {
    let Some(mover) = view
        .units
        .iter()
        .find(|u| u.owner == view.me && u.id == unit)
    else {
        return RoutePreview::none();
    };
    let from = mover.pos;
    let kind = mover.kind;
    if let Some(city) = view.cities.iter().find(|c| c.pos == to)
        && !can_enter(view, kind, Some(city.owner), true)
    {
        return RoutePreview::none();
    }
    if view.units.iter().any(|other| {
        other.id != mover.id
            && other.military == mover.military
            && other.pos == to
            && team_of(view, other.owner).and_then(|t| relation_with(view, t))
                == Some(RelationState::Alliance)
    }) {
        return RoutePreview::none();
    }
    let border = BorderSteps::new(view, kind);
    let view_cost = ViewCost::new(view, mover);
    let terrain = |h: Hex, prev: Option<Hex>| view_cost.cost(h, prev);
    let start = TurnStart::new(view, mover.owner);
    let find = |a: Hex, b: Hex, cost: &dyn Fn(Hex, Option<Hex>) -> Option<i32>| {
        find_path(view, &border, a, b, cost)
    };
    let own_order = pending_unit_order(orders, mover.id);

    let mut reserved = BTreeSet::new();
    let mut persistent = BTreeSet::new();
    let mut reserved_by: BTreeMap<Hex, &UnitView> = BTreeMap::new();
    // Tiles the route may not enter: enemies and units of other teams. Friends that stay are passable.
    let mut parked = BTreeSet::new();
    let mut hostiles = BTreeSet::new();
    // Friends of the mover's class by tile, and whether each stays put this turn.
    let mut friends: BTreeMap<Hex, Friend> = BTreeMap::new();
    let mut units: Vec<&UnitView> = view.units.iter().collect();
    units.sort_by_key(|u| u.id);
    for u in units {
        if u.id == mover.id {
            continue;
        }
        if at_war(view, u.owner) {
            parked.insert(u.pos);
            hostiles.insert(u.pos);
            continue;
        }
        if u.military != mover.military {
            continue;
        }
        let order = pending_unit_order(orders, u.id);
        let auto_path = match order {
            Some(Order::SetAutomation { path, .. }) => Some(path),
            _ => None,
        };
        let target = match order {
            Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }) => Some(*to),
            _ => auto_path
                .and_then(|p| p.last().copied())
                .or(if order.is_some() { None } else { u.goto }),
        };
        let team = team_of(view, u.owner);
        let friend = team == Some(view.team)
            || team.is_some_and(|t| relation_with(view, t) == Some(RelationState::Alliance));
        let Some(target) = target.filter(|_| u.owner == view.me) else {
            if friend {
                friends.insert(
                    u.pos,
                    Friend {
                        unit: u,
                        stays: true,
                    },
                );
            } else {
                parked.insert(u.pos);
            }
            continue;
        };
        let route: Option<Vec<Hex>> = match order {
            Some(Order::MoveUnitPath { path, .. }) => Some(path.clone()),
            _ => match auto_path {
                Some(p) => Some(p.clone()),
                None if order.is_none() && !u.path.is_empty() => Some(u.path.clone()),
                None => find(u.pos, target, &terrain),
            },
        };
        let route = route.unwrap_or_default();
        if route.is_empty() || attacks_in_place(view, u.pos, u.military, target) {
            friends.insert(
                u.pos,
                Friend {
                    unit: u,
                    stays: true,
                },
            );
            continue;
        }
        friends.insert(
            u.pos,
            Friend {
                unit: u,
                stays: false,
            },
        );
        // Core reserves only already declared steps in the current movement round. A later
        // unit's route, and even an earlier unit's second step, cannot preempt this first step.
        let first = route[0];
        if u.id < mover.id && !reserved_by.contains_key(&first) {
            let friend_cost = view_cost.for_unit(u);
            let available = u.max_moves + start.bonus(u.pos);
            let transit = first != target
                && available > friend_cost.cost(first, Some(u.pos)).unwrap_or(available)
                && !attacks_in_place(view, first, u.military, target);
            if transit {
                reserved.insert(first);
            } else {
                persistent.insert(first);
            }
            reserved_by.insert(first, u);
        }
    }
    for city in view.cities.iter() {
        let hostile = at_war(view, city.owner)
            || (team_of(view, city.owner) != Some(view.team)
                && team_of(view, city.owner).and_then(|t| relation_with(view, t))
                    != Some(RelationState::Alliance));
        if hostile {
            parked.insert(city.pos);
            hostiles.insert(city.pos);
        }
    }
    let risky = |h: Hex| friends.get(&h).is_some_and(|f| !f.stays);
    // A friend that stays this turn: crossed in one hop, never ended on (core `path::hop`).
    let stationary = |h: Hex| friends.get(&h).is_some_and(|f| f.stays);
    let first_moves = mover.max_moves + start.bonus(from);
    let max_moves = mover.max_moves;
    let blocked_parked = |h: Hex| parked.contains(&h);

    // TS `crossedBy`: the stationary friends `path` passes through in a hop it can make.
    let crossed_by = |path: &[Hex]| -> Vec<Hex> {
        let mut faulty = BTreeSet::new();
        for f in crossing_faults(
            path,
            &terrain,
            &blocked_parked,
            &stationary,
            max_moves,
            from,
            &start,
        ) {
            if let Some(k) = path.iter().position(|h| *h == f) {
                for h in &path[k..] {
                    if !stationary(*h) {
                        break;
                    }
                    faulty.insert(*h);
                }
            }
        }
        path[..path.len().saturating_sub(1)]
            .iter()
            .copied()
            .filter(|h| stationary(*h) && !faulty.contains(h))
            .collect()
    };
    let no_hostiles = |h: Hex, prev: Option<Hex>| {
        if h != to && hostiles.contains(&h) {
            None
        } else {
            terrain(h, prev)
        }
    };
    let risk = |path: Option<Vec<Hex>>| -> RoutePreview {
        let Some(path) = path else {
            return RoutePreview::none();
        };
        let crossed = crossed_by(&path);
        let crossing = |h: Hex| crossed.contains(&h);
        let steps = path_turns(
            &path,
            &terrain,
            (max_moves, first_moves, from),
            &start,
            Some(&crossing),
        );
        let found = (|| {
            // Only this turn's steps are predictable: by later turns the friend has new orders.
            for step in &steps {
                if step.turn > 1 || step.hex == to {
                    break;
                }
                if let Some(f) = friends.get(&step.hex)
                    && !(f.stays && crossing(step.hex))
                {
                    return Some(RouteRisk::on(step.hex, f.unit.id, f.stays));
                }
                if let Some(claimant) = reserved_by.get(&step.hex)
                    && from.distance(step.hex) == 1
                {
                    return Some(RouteRisk {
                        reserved: true,
                        persistent: persistent.contains(&step.hex),
                        ..RouteRisk::on(step.hex, claimant.id, false)
                    });
                }
            }
            if let Some(f) = friends.get(&to)
                && f.stays
            {
                return Some(RouteRisk {
                    destination: true,
                    ..RouteRisk::on(to, f.unit.id, true)
                });
            }
            let direct = find(from, to, &no_hostiles)?;
            let total = |p: &[Hex]| {
                let mut prev = from;
                let mut sum = 0;
                for &h in p {
                    sum += terrain(h, Some(prev)).unwrap_or(1);
                    prev = h;
                }
                sum
            };
            if total(&direct) < total(&path) {
                for h in &direct[..direct.len().saturating_sub(1)] {
                    if let Some(f) = friends.get(h)
                        && f.stays
                    {
                        return Some(RouteRisk {
                            detour: true,
                            ..RouteRisk::on(*h, f.unit.id, true)
                        });
                    }
                    if let Some(unit) = reserved_by.get(h) {
                        return Some(RouteRisk {
                            detour: true,
                            reserved: true,
                            persistent: persistent.contains(h),
                            ..RouteRisk::on(*h, unit.id, false)
                        });
                    }
                }
            }
            None
        })();
        let attack = hostiles.contains(&to) || attacks_in_place(view, from, mover.military, to);
        RoutePreview {
            turns: arrival_turn(&steps),
            attack,
            attack_in_place: attacks_in_place(view, from, mover.military, to),
            path: Some(path),
            steps,
            risk: found,
            crossed,
        }
    };
    if let Some(Order::MoveUnitPath { to: t, path, .. }) = own_order
        && *t == to
    {
        return risk(Some(path.clone()));
    }
    if own_order.is_none() && mover.goto == Some(to) && !mover.path.is_empty() {
        return risk(Some(mover.path.clone()));
    }
    // Showing an already confirmed order must show the route that will actually be submitted.
    let route = |avoid_pending: bool| {
        let blocked = |h: Hex| {
            parked.contains(&h)
                || (avoid_pending && from.distance(h) == 1 && persistent.contains(&h))
        };
        let waiting = |_: Hex| false;
        let claimed = |h: Hex| avoid_pending && from.distance(h) == 1 && reserved.contains(&h);
        let occ = Occupancy {
            blocked: &blocked,
            passable: &stationary,
            waiting: &waiting,
            risky: &risky,
            reserved: &claimed,
        };
        route_around_friends(
            view,
            &border,
            from,
            to,
            &terrain,
            &occ,
            (first_moves, max_moves),
            &start,
        )
    };
    // A single-hex choke has no detour: keep the route, and let core sequence own traffic.
    let planned = route(true)
        .or_else(|| route(false))
        .or_else(|| find(from, to, &no_hostiles));
    risk(planned)
}
