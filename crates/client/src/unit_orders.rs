//! The unit orders beyond moving: shooting, exploring, routes with stops and veteran promotions. Mirrors
//! `app/src/rangedTargets.ts` (`rangedEnemyAt`, `shootsOnTap` in normal mode), `app/src/commands.ts` (`waypointRoute`),
//! `app/src/automation.ts::isExploring`, `app/src/path.ts::joinRoute` and `app/src/orders.ts`
//! (`pendingPromoteOrder`).

use crate::doomed::{can_shoot, shot_clear};
use crate::path::{PathStep, TurnStart, ViewCost, path_turns};
use crate::plan::pending_unit_order;
use crate::rel::at_war;
use crate::route::{RouteOptions, preview_route_with};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Automation, Hex, Order, UnitId, VeteranPerk};

/// TS `emptyCampAt`: a barbarian camp in sight with no unit on it (a shot destroys it).
pub fn empty_camp_at(view: &PlayerView, h: Hex) -> bool {
    view.barbarian_camps.iter().any(|c| c.visible && c.pos == h)
        && !view.units.iter().any(|u| u.pos == h)
}

/// TS `rangedEnemyAt`: a target a ranged attack can hit now: a military unit or city at War, or
/// an empty barbarian camp in sight.
pub fn ranged_enemy_at(view: &PlayerView, h: Hex) -> bool {
    view.cities
        .iter()
        .any(|c| c.pos == h && at_war(view, c.owner))
        || view
            .units
            .iter()
            .any(|u| u.pos == h && u.military && at_war(view, u.owner))
        || empty_camp_at(view, h)
}

/// TS `shootsOnTap` (normal mode): a tap on `h` shoots instead of charging. The unit is one of
/// the viewer's that fights only at range (an Archer, not a Keshig), and a target at War there
/// is in sight, in range, with a clear line. Otherwise the tap stays a move, as it does on an empty
/// barbarian camp: walking in earns its Gold, and only the Ranged Attack order shoots it.
pub fn shoots_on_tap(view: &PlayerView, unit: &UnitView, h: Hex) -> bool {
    !legatum_core::data::attacks_in_melee(unit.kind)
        && !empty_camp_at(view, h)
        && shot_at(view, unit, h)
}

/// TS `hasRangedShot`'s test for one tile: the viewer's unit with a ranged strength, an Archer or a Keshig, can
/// fire at `h`: a target at War is there, in sight, in range, with a clear line. A Keshig fires only when told
/// to (its Ranged Attack), since a tap on an enemy charges it.
pub fn shot_at(view: &PlayerView, unit: &UnitView, h: Hex) -> bool {
    if unit.owner != view.me || unit.ranged <= 0 {
        return false;
    }
    let d = unit.pos.distance(h);
    if d < 1 || d > unit.range || !view.tile(h).is_some_and(|t| t.visible) {
        return false;
    }
    ranged_enemy_at(view, h) && shot_clear(view, unit, h)
}

/// The unit may shoot this turn at all (TS `canShoot`): moves left, not holding a city down,
/// not embarked, not in closed foreign land.
pub fn may_shoot(view: &PlayerView, unit: &UnitView) -> bool {
    can_shoot(view, unit)
}

/// TS `isExploring`: this turn's order wins over the unit's saved automation.
pub fn is_exploring(unit: &UnitView, orders: &[Order]) -> bool {
    match pending_unit_order(orders, unit.id) {
        Some(Order::SetAutomation { automation, .. }) => *automation == Some(Automation::Explore),
        Some(_) => false,
        None => unit.automation == Some(Automation::Explore),
    }
}

/// TS `waypointRoute`: the route a stop is added to. The unit's queued exact route, or a queued move to a tile next to
/// `unit` (a one-tile move is queued as `MoveUnit`) as a route of that one tile, so adding a stop keeps the move the
/// player gave.
pub fn waypoint_route(orders: &[Order], unit: &UnitView) -> Option<Vec<Hex>> {
    orders.iter().find_map(|o| match o {
        Order::MoveUnitPath { unit: u, path, .. } if *u == unit.id => Some(path.clone()),
        Order::MoveUnit { unit: u, to } if *u == unit.id && unit.pos.distance(*to) == 1 => {
            Some(vec![*to])
        }
        _ => None,
    })
}

/// A route of stops ending on `end` ends in an attack, so no stop is added to it (TS `addWaypointSelected`): an enemy
/// there, counting a War declared this turn, which is only queued while the view still says Peace (TS `enemyAt` on
/// `withQueuedWars`). A teammate's, an ally's or a team at Peace's tile is no attack.
pub fn route_ends_in_attack(view: &PlayerView, orders: &[Order], end: Hex) -> bool {
    match crate::diplomacy::with_queued_wars(view, orders) {
        Some(v) => crate::intent::enemy_at(&v, end),
        None => crate::intent::enemy_at(view, end),
    }
}

/// TS `queuedAttack`: where the unit's queued move attacks (a War declared this turn counts), if it does. A stop is
/// refused on it, whether it is a route or a move to a tile further off (a move onto a team at Peace is queued as a
/// plain `MoveUnit` once War on them is declared), so Shift+right-click never replaces the attack.
pub fn queued_attack(view: &PlayerView, orders: &[Order], unit: UnitId) -> Option<Hex> {
    match crate::plan::pending_unit_order(orders, unit)? {
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
            route_ends_in_attack(view, orders, *to).then_some(*to)
        }
        _ => None,
    }
}

/// TS `joinRoute`: `route` then `leg`, cut back wherever it comes back to a tile it already
/// passed (or to `from`), so the joined route never loops.
pub fn join_route(from: Hex, route: &[Hex], leg: &[Hex]) -> Vec<Hex> {
    let mut out: Vec<Hex> = Vec::new();
    for &h in route.iter().chain(leg) {
        if h == from {
            out.clear();
            continue;
        }
        match out.iter().position(|&x| x == h) {
            Some(k) => out.truncate(k + 1),
            None => out.push(h),
        }
    }
    out
}

/// The next leg of a route with stops, without its start tile: from the end of `base` (the route so far) to `to`,
/// planned round units like any route (TS `commands.ts::addWaypointSelected`: `previewPath(view, end, to, others,
/// unit, { clears })`). With no route so far it is the first stop, planned as a move is (TS `moveSelected(to, true)`:
/// round known enemy reach too). `orders` are this turn's; the unit's own is left out, as the leg replaces it.
pub fn route_leg(
    view: &PlayerView,
    orders: &[Order],
    unit: &UnitView,
    base: &[Hex],
    to: Hex,
) -> Option<Vec<Hex>> {
    let others = crate::marks::others(orders, unit.id);
    let options = match base.last() {
        Some(&end) => RouteOptions::leg(end),
        None => RouteOptions::player(),
    };
    preview_route_with(view, &others, unit.id, to, &options)
        .path
        .filter(|p| !p.is_empty())
}

/// The turns along an exact route the unit follows as given, with no friends crossed (TS `planTurns` without
/// `crossable`): for a route of stops the planner refuses to preview (it ends on an ally or a closed city), which
/// `MapCards.tsx` still draws.
pub fn route_steps(view: &PlayerView, unit: &UnitView, path: &[Hex]) -> Vec<PathStep> {
    let cost = ViewCost::new(view, unit);
    let terrain = |h: Hex, prev: Option<Hex>| cost.route_cost(h, prev, path.last().copied());
    let start = TurnStart::new(view, unit.owner);
    let first_moves = unit.max_moves + start.bonus(unit.pos);
    path_turns(
        path,
        &terrain,
        (unit.max_moves, first_moves, unit.pos),
        &start,
        None,
    )
}

/// TS `pendingPromoteOrder`: the perk queued for `unit` this turn.
pub fn pending_promotion(orders: &[Order], unit: UnitId) -> Option<VeteranPerk> {
    orders.iter().find_map(|o| match o {
        Order::PromoteUnit { unit: u, perk } if *u == unit => Some(*perk),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::{Faction, GameSetup, PlayerId, Terrain, UnitKind};

    /// A Spearman of the viewer's, as its view shows it.
    fn spearman() -> (PlayerView, UnitView) {
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let id = spawn_unit(
            &mut state,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(4, 4),
        );
        let view = legatum_core::view::player_view(&state, PlayerId(0));
        let unit = view.units.iter().find(|u| u.id == id).unwrap().clone();
        (view, unit)
    }

    #[test]
    fn joined_routes_never_loop() {
        // app/src/path.ts `joinRoute`.
        let h = |q, r| Hex::new(q, r);
        let from = h(0, 0);
        assert_eq!(
            join_route(from, &[h(1, 0), h(2, 0)], &[h(3, 0), h(4, 0)]),
            [h(1, 0), h(2, 0), h(3, 0), h(4, 0)]
        );
        // Back over its own track: cut at the tile it returns to.
        assert_eq!(
            join_route(from, &[h(1, 0), h(2, 0), h(3, 0)], &[h(2, 0), h(2, 1)]),
            [h(1, 0), h(2, 0), h(2, 1)]
        );
        // Back through the start: the route starts again from there.
        assert_eq!(join_route(from, &[h(1, 0)], &[from, h(-1, 0)]), [h(-1, 0)]);
    }

    #[test]
    fn exploring_follows_this_turns_order_first() {
        let (_, mut u) = spearman();
        assert!(!is_exploring(&u, &[]));
        u.automation = Some(Automation::Explore);
        assert!(is_exploring(&u, &[]));
        let stop = Order::SetAutomation {
            unit: u.id,
            automation: None,
            path: Vec::new(),
            stop_reason: None,
        };
        assert!(!is_exploring(&u, &[stop]));
        assert!(!is_exploring(&u, &[Order::SkipUnit { unit: u.id }]));
    }
}
