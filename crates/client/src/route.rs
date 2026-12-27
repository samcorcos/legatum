//! The route a move order is confirmed with, and what may stop it this turn. Mirrors
//! `app/src/path.ts::previewRoute` (every option: `avoidEnemyReach`, `clears`, `exact`, and a
//! start other than the unit's tile for a Shift stop's leg) and `planTurns`.
//!
//! Planning is for the coming turn (full moves plus the road or Coast bonus). Friends that stay
//! put are passed through in one hop, never ended on, as the core resolves it; friends moving
//! out this turn are a tie-break. With `avoid_enemy_reach`, among routes that take the same turns
//! it prefers steps known enemies cannot strike (`enemy_reach.rs`) and reports `danger` when none
//! is clear. With `clears`, a friend whose queued melee attack is sure to kill its target is a
//! free tile (core `movement::sure_to_clear`, from the battle forecast). The danger and risk
//! sentences stay in the UI; this returns the typed risk. The engine's own pathing stays
//! authoritative: this is what the player is shown and what is ordered.

use crate::enemy_reach::EnemyReach;
use crate::path::{
    Occupancy, PathStep, TurnStart, ViewCost, arrival_turn, crossing_faults, find_path, path_turns,
    route_around_friends,
};
use crate::plan::pending_unit_order;
use crate::rel::{BorderSteps, at_war, can_enter, relation_with, team_of};
use legatum_core::diplomacy::RelationState;
use legatum_core::forecast::{AttackMode, forecast_attack_mode};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, Order, UnitId};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// How to plan (TS `RouteOptions`, plus the start TS passes as `from`). The default is the plain
/// planner (the wasm `routes` request without options, as the parity checks call it);
/// `RouteOptions::player()` is what the web orders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RouteOptions {
    /// Plan from here instead of the unit's tile: a Shift stop's leg, from the end of the route
    /// so far (TS `previewPath(view, end, to, ...)`).
    pub from: Option<Hex>,
    /// Among routes that take the same turns, prefer steps known enemies cannot strike, and
    /// report `danger` when none is clear (TS `avoidEnemyReach`).
    pub avoid_enemy_reach: bool,
    /// A friend whose queued melee attack is sure to clear its own tile is a free tile (TS
    /// `clears` with `suresToClear`, core `movement::sure_to_clear`; issue 892).
    pub clears: bool,
    /// Check this exact route (a route built from stops) for the usual warnings, never replacing
    /// it (TS `exact`).
    pub exact: Option<Vec<Hex>>,
}

impl RouteOptions {
    /// What a right-click or a confirmed tap orders (TS `commands.ts::moveSelected`).
    pub fn player() -> Self {
        Self {
            avoid_enemy_reach: true,
            clears: true,
            ..Self::default()
        }
    }

    /// A Shift stop's leg from the end of the route so far (TS `commands.ts::addWaypointSelected`).
    pub fn leg(from: Hex) -> Self {
        Self {
            from: Some(from),
            clears: true,
            ..Self::default()
        }
    }
}

/// Known enemies can strike the unit on this turn's route (TS `RouteDanger`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteDanger {
    /// On its first step.
    Leaving,
    /// Later on this turn's route.
    Way,
}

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
    /// Set only with `avoid_enemy_reach` when no route within the same turns is clear of known
    /// enemy reach (TS `danger`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub danger: Option<RouteDanger>,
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
            danger: None,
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

/// TS `suresToClear` (core `movement::sure_to_clear`, from the attack forecast): `friend`, one of
/// the viewer's melee units, attacks the enemy military unit on adjacent `target` (a city still
/// at HP never counts), kills it for certain and cannot lose. `forecast_view` is the view the
/// forecasts run on: the viewer's own units are out of their campaigns (an order of the
/// player's gives up a Prepared assault), as the web client's forecast view is.
pub fn sure_to_clear(
    view: &PlayerView,
    forecast_view: &PlayerView,
    friend: &UnitView,
    target: Hex,
) -> bool {
    if friend.owner != view.me
        || !friend.military
        || !legatum_core::data::attacks_in_melee(friend.kind)
        || friend.pos.distance(target) != 1
        || view.can_attack_peak(friend.owner, friend.kind, target)
    {
        return false;
    }
    if view.cities.iter().any(|c| c.pos == target && c.hp > 0) {
        return false;
    }
    if !view
        .units
        .iter()
        .any(|v| v.pos == target && v.military && at_war(view, v.owner))
    {
        return false;
    }
    forecast_attack_mode(forecast_view, friend.id, target, AttackMode::Melee)
        .is_some_and(|f| !f.ranged && f.win_chance == 100 && f.loss_chance == 0)
}

/// The web client's forecast view of `view`: the viewer's units out of their campaigns.
pub fn forecast_view(view: &PlayerView) -> PlayerView {
    let mut v = view.clone();
    for u in v.units.iter_mut().filter(|u| u.owner == view.me) {
        u.prepared = false;
    }
    v
}

/// Preview `unit` moving to `to` with this turn's pending `orders`, the plain planner (TS
/// `previewRoute(view, unit.pos, to, orders, unit.id)`).
pub fn preview_route(view: &PlayerView, orders: &[Order], unit: UnitId, to: Hex) -> RoutePreview {
    preview_route_with(view, orders, unit, to, &RouteOptions::default())
}

/// The route a right-click or a confirmed tap orders, with what the card says about it (TS
/// `commands.ts::moveSelected`, `previewRoute` with `avoidEnemyReach` and `clears`).
pub fn player_route(view: &PlayerView, orders: &[Order], unit: UnitId, to: Hex) -> RoutePreview {
    preview_route_with(view, orders, unit, to, &RouteOptions::player())
}

/// Preview `unit` moving to `to` with this turn's pending `orders` (TS `previewRoute(view, from,
/// to, orders, unit.id, options)`, `from` the unit's tile unless `options.from` says otherwise).
pub fn preview_route_with(
    view: &PlayerView,
    orders: &[Order],
    unit: UnitId,
    to: Hex,
    options: &RouteOptions,
) -> RoutePreview {
    let Some(mover) = view
        .units
        .iter()
        .find(|u| u.owner == view.me && u.id == unit)
    else {
        return RoutePreview::none();
    };
    let from = options.from.unwrap_or(mover.pos);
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
    let terrain = |h: Hex, prev: Option<Hex>| view_cost.route_cost(h, prev, Some(to));
    let start = TurnStart::new(view, mover.owner);
    let find = |a: Hex, b: Hex, cost: &dyn Fn(Hex, Option<Hex>) -> Option<i32>| {
        find_path(view, &border, a, b, cost)
    };
    let own_order = pending_unit_order(orders, mover.id);
    let forecasts: OnceCell<PlayerView> = OnceCell::new();
    let clears = |friend: &UnitView, target: Hex| {
        options.clears
            && sure_to_clear(
                view,
                forecasts.get_or_init(|| forecast_view(view)),
                friend,
                target,
            )
    };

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
                None => {
                    let cost = view_cost.for_unit(u);
                    find(u.pos, target, &|h, prev| {
                        cost.route_cost(h, prev, Some(target))
                    })
                }
            },
        };
        let route = route.unwrap_or_default();
        if route.is_empty() || attacks_in_place(view, u.pos, u.military, target) {
            // A friend sure to clear its tile is a free tile for this route (issue 892).
            if !route.is_empty() && clears(u, target) {
                continue;
            }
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
    let risk = |path: Vec<Hex>| -> RoutePreview {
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
            danger: None,
        }
    };
    // Showing an already confirmed order must show the route that will actually be submitted.
    let route = |avoid_pending: bool, avoid: &BTreeSet<Hex>| {
        let blocked = |h: Hex| {
            parked.contains(&h)
                || avoid.contains(&h)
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
    let plan = |avoid: &BTreeSet<Hex>| route(true, avoid).or_else(|| route(false, avoid));
    let attacking = hostiles.contains(&to) || attacks_in_place(view, mover.pos, mover.military, to);
    // TS `guard`: among routes in as few turns, one known enemies cannot strike. A confirmed or
    // exact route (`replan` false) is only checked, never replaced.
    let guard = |routed: RoutePreview, replan: bool| -> RoutePreview {
        if !options.avoid_enemy_reach || attacking {
            return routed;
        }
        let Some(path) = routed.path.clone() else {
            return routed;
        };
        let safe = safer_route(
            view,
            mover,
            to,
            path,
            replan.then_some(&plan as &Replan),
            &|p: &[Hex]| {
                path_turns(
                    p,
                    &terrain,
                    (max_moves, first_moves, from),
                    &start,
                    Some(&stationary),
                )
            },
        );
        let mut out = match safe.path {
            Some(p) => risk(p),
            None => routed,
        };
        out.danger = safe.danger;
        out
    };
    if let Some(exact) = &options.exact {
        return guard(risk(exact.clone()), false);
    }
    // A confirmed route, or the unit's standing one, is shown as it is, but only from the unit's tile: a leg from
    // another tile (a Shift stop's) must start there.
    let at_unit = from == mover.pos;
    if let Some(Order::MoveUnitPath { to: t, path, .. }) = own_order
        && *t == to
        && at_unit
    {
        return guard(risk(path.clone()), false);
    }
    if at_unit && own_order.is_none() && mover.goto == Some(to) && !mover.path.is_empty() {
        return guard(risk(mover.path.clone()), false);
    }
    match plan(&BTreeSet::new()).or_else(|| find(from, to, &no_hostiles)) {
        Some(path) => guard(risk(path), true),
        None => RoutePreview::none(),
    }
}

/// Plan again with these tiles walled off (TS `saferRoute`'s `replan`).
type Replan<'a> = dyn Fn(&BTreeSet<Hex>) -> Option<Vec<Hex>> + 'a;

/// What `safer_route` settled on: a different route (`None` keeps the one given) and the danger
/// left on it.
struct Safer {
    path: Option<Vec<Hex>>,
    danger: Option<RouteDanger>,
}

/// TS `saferRoute`: among routes that take the same number of turns, the one whose first step
/// (then whose other steps this turn) known enemies cannot strike. With no such route the
/// original is kept and `danger` says what is exposed. With no `replan` (a confirmed route) it is
/// only checked, never replaced.
fn safer_route(
    view: &PlayerView,
    mover: &UnitView,
    to: Hex,
    path: Vec<Hex>,
    replan: Option<&Replan>,
    turns: &dyn Fn(&[Hex]) -> Vec<PathStep>,
) -> Safer {
    let reach = EnemyReach::new(view);
    if !reach.any() {
        return Safer {
            path: None,
            danger: None,
        };
    }
    let turns_of = |p: &[Hex]| arrival_turn(&turns(p));
    let base_turns = turns_of(&path);
    // TS `exposedSteps`: this turn's steps known enemies can strike. The j-th tile is where the
    // unit stands at the start of round j + 1; the turn's last tile is where it stops. The
    // destination is the player's choice, so it is never counted.
    let score = |p: &[Hex]| -> (bool, Vec<Hex>, usize) {
        let mut first = false;
        let mut hexes = Vec::new();
        for (i, s) in turns(p).iter().filter(|s| s.turn == 1).enumerate() {
            if s.hex == to
                || !reach.threatened_for(s.hex, i as i32 + 1, s.ends_turn, mover.military)
            {
                continue;
            }
            hexes.push(s.hex);
            if i == 0 {
                first = true;
            }
        }
        let rank = if first { 1000 } else { 0 } + hexes.len();
        (first, hexes, rank)
    };
    let (mut first, mut hexes, mut rank) = score(&path);
    let mut best: Option<Vec<Hex>> = None;
    let mut avoid = BTreeSet::new();
    if let Some(replan) = replan {
        for _ in 0..4 {
            if hexes.is_empty() {
                break;
            }
            avoid.extend(hexes.iter().copied());
            let Some(alt) = replan(&avoid) else {
                break;
            };
            if turns_of(&alt) > base_turns {
                break;
            }
            let (f, h, r) = score(&alt);
            let clear = h.is_empty();
            if r < rank {
                (first, hexes, rank) = (f, h, r);
                best = Some(alt);
            }
            if clear {
                break;
            }
        }
    }
    Safer {
        path: best,
        danger: (!hexes.is_empty()).then_some(if first {
            RouteDanger::Leaving
        } else {
            RouteDanger::Way
        }),
    }
}
