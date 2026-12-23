//! What the map marks for the turn being planned: the selection, the selected unit's reach, the route it would take
//! and the lines of the other units' pending orders. Mirrors the inputs `app/src/map/MapCanvas.tsx` hands its
//! renderer (`pendingMove`, `previewDestination` in `map/intent.ts`, `pathInfo`, `pendingLines`, `hover`,
//! `hoverSelect`, the Shift `waypointBase`). The iPhone's
//! session and the web's Rust map (`crates/painted-map-web`) both build their marks here; `crates/render` draws them.

use crate::intent::{PointerIntent, TapMode, TapOrder, pointer_intent};
use crate::plan::{pending_unit_order, unit_action};
use crate::reach::reach_tiles;
use crate::route::{RouteOptions, RoutePreview, preview_route_with};
use crate::unit_orders::{join_route, route_leg, shoots_on_tap, waypoint_route};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{CityId, Hex, Order, UnitId};
use serde::{Deserialize, Serialize};

/// A route drawn on the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    /// Where the unit stands.
    pub from: Hex,
    pub steps: Vec<RouteStep>,
    /// In attack ink.
    pub attack: bool,
    /// Waiting for a second tap: the last roundel is inverted with a tap-again ring (`pathConfirm`).
    pub confirm: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteStep {
    pub hex: Hex,
    /// 1-based turn the unit enters it.
    pub turn: i32,
    /// A turn ends here: a roundel.
    pub ends_turn: bool,
}

/// A line from a unit to where its pending order sends it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PendingLine {
    pub from: Hex,
    pub to: Hex,
    pub attack: bool,
}

/// What is selected on the map (the web's `selection`): a unit, a city, or an aircraft in a city's hangar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Picked {
    Unit(UnitId),
    City(CityId),
    /// Its mark is on its base (TS `drawSelection` for `selectedAir`).
    Air(UnitId),
}

/// The turn's marks (`legatum_render::Marks` without the air, campaign and lens marks).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TurnMarks {
    /// The selected unit's or city's tile.
    pub selected: Option<Hex>,
    /// Where the selected unit can go this turn, and where it stands (with Shift held over a route of stops, where that
    /// route ends).
    pub reach: Vec<Hex>,
    pub reach_from: Option<Hex>,
    pub route: Option<Route>,
    /// The other units' pending moves and shots.
    pub pending: Vec<PendingLine>,
    /// The tile under the mouse: a hex outline (`hover` in `render.ts`).
    pub hover: Option<Hex>,
    /// A click there would select the player's own unit or city: a ring in the player's colour (`hoverSelect`).
    pub hover_select: bool,
}

/// What the player is doing on the map: the input to [`turn_marks`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub selected: Option<Picked>,
    /// A tap waiting for its second tap.
    pub tap: Option<TapOrder>,
    /// The tile under the mouse (never on a touch screen).
    pub hover: Option<Hex>,
    pub mode: TapMode,
    /// Where a route dragged from the unit ends (the mouse is still down).
    pub drag: Option<Hex>,
    /// Shift is held: the route and the reach go on from the end of the unit's queued route of stops.
    pub stops: bool,
    /// Ping is armed: the hover marks a tile for the team, so no route and no select ring.
    pub ping: bool,
}

/// The viewer's own unit `id`, while the game goes on.
pub fn own_unit(view: &PlayerView, id: UnitId) -> Option<&UnitView> {
    if view.finished {
        return None;
    }
    view.units.iter().find(|u| u.id == id && u.owner == view.me)
}

/// `orders` without `unit`'s own action: a route is planned as if this order replaced it.
pub fn others(orders: &[Order], unit: UnitId) -> Vec<Order> {
    orders
        .iter()
        .filter(|o| unit_action(o) != Some(unit))
        .cloned()
        .collect()
}

/// TS `previewDestination`: what the route preview leads to. An explicit tap wins; the hovered tile counts when it
/// would be a move or an attack; else the unit's pending destination. Over a tile that selects, only a tap shows.
pub fn preview_destination(
    intent: PointerIntent,
    hover: Option<Hex>,
    active: Option<Hex>,
    pending: Option<Hex>,
) -> Option<Hex> {
    match intent {
        PointerIntent::Select => active,
        PointerIntent::Peaceful => active.or(pending),
        PointerIntent::Move | PointerIntent::Attack => active.or(hover).or(pending),
        PointerIntent::None => active.or(pending),
    }
}

/// The marks for `pointer` with this turn's `orders`. `other` draws the orders this does not (an aircraft's, from its
/// base), in the orders' sequence.
pub fn turn_marks(
    view: &PlayerView,
    orders: &[Order],
    pointer: &Pointer,
    other: impl Fn(&Order) -> Option<PendingLine>,
) -> TurnMarks {
    let unit = match pointer.selected {
        Some(Picked::Unit(id)) => own_unit(view, id),
        _ => None,
    };
    let selected = match pointer.selected {
        Some(Picked::Unit(_)) => unit.map(|u| u.pos),
        Some(Picked::City(id)) => view.cities.iter().find(|c| c.id == id).map(|c| c.pos),
        Some(Picked::Air(id)) => view
            .aircraft
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| view.cities.iter().find(|c| c.id == a.city))
            .map(|c| c.pos),
        None => None,
    };
    let w = view.width.max(1) as usize;
    let moving = unit.filter(|u| u.max_moves > 0);
    // Shift held over a route of stops: the reach starts where the route ends, with what moves it leaves.
    let base = unit
        .filter(|_| pointer.stops)
        .and_then(|u| waypoint_route(orders, u.id))
        .filter(|b| !b.is_empty());
    let reach_start = moving.map(|u| match (base, unit) {
        (Some(b), Some(u)) => {
            let end = *b.last().unwrap();
            (
                UnitView {
                    pos: end,
                    ..u.clone()
                },
                Some(route_moves_left(view, u, b)),
            )
        }
        _ => (u.clone(), None),
    });
    let reach = reach_start
        .as_ref()
        .map(|(u, left)| {
            reach_tiles(view, u, *left)
                .into_iter()
                .map(|i| Hex::from_offset((i % w) as i32, (i / w) as i32))
                .collect()
        })
        .unwrap_or_default();
    let route = unit.and_then(|u| unit_route(view, orders, pointer, u));
    let pending = orders
        .iter()
        .filter_map(|o| {
            let (id, to, ranged) = match o {
                Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                    (*unit, *to, false)
                }
                Order::RangedAttack { unit, target } => (*unit, *target, true),
                o => return other(o),
            };
            // The selected unit's route is drawn on its own; its queued shot is a line like the others'.
            let u = own_unit(view, id).filter(|u| ranged || Some(u.id) != unit.map(|s| s.id))?;
            Some(PendingLine {
                from: u.pos,
                to,
                attack: ranged || crate::intent::enemy_at(view, to),
            })
        })
        .collect();
    let hover = pointer.hover.filter(|h| view.index(*h).is_some());
    // A unit that fights only at range aims at what it can hit (TS `aim`): no select ring then.
    let aim = match (unit, hover) {
        (Some(u), Some(h)) if pointer.mode == TapMode::Normal && shoots_on_tap(view, u, h) => {
            TapMode::Ranged
        }
        _ => pointer.mode,
    };
    let hover_select = !pointer.ping
        && hover.is_some_and(|h| pointer_intent(view, unit, h, aim) == PointerIntent::Select);
    TurnMarks {
        selected,
        reach,
        reach_from: reach_start.map(|(u, _)| u.pos),
        route,
        pending,
        hover,
        hover_select,
    }
}

/// TS `routeMovesLeft`: the moves `unit` has left at the end of `path` this turn (none once a step needs a new turn).
pub fn route_moves_left(view: &PlayerView, unit: &UnitView, path: &[Hex]) -> i32 {
    let cost = crate::path::ViewCost::new(view, unit);
    let mut left = unit.max_moves;
    let mut prev = unit.pos;
    for &h in path {
        let c = cost.cost(h, Some(prev)).unwrap_or(1);
        if left <= 0 || (left < unit.max_moves && left < c) {
            return 0;
        }
        left = (left - c).max(0);
        prev = h;
    }
    left
}

/// The selected unit's route: to the tapped tile, the hovered one, or where its order sends it.
fn unit_route(
    view: &PlayerView,
    orders: &[Order],
    pointer: &Pointer,
    u: &UnitView,
) -> Option<Route> {
    let tap = pointer.tap.filter(|t| t.unit == u.id);
    // A shot aimed or hovered draws no route: it is a line to the target. Armed Ping owns the hover: no route at all.
    if tap.is_some_and(|t| t.mode == TapMode::Ranged)
        || pointer.mode == TapMode::Ranged
        || pointer.ping
    {
        return None;
    }
    let order = pending_unit_order(orders, u.id);
    let pending = match order {
        Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }) => Some(*to),
        Some(_) => None,
        None => u.goto,
    };
    let hover = pointer.hover.filter(|h| !shoots_on_tap(view, u, *h));
    let intent = hover.map_or(PointerIntent::None, |h| {
        pointer_intent(view, Some(u), h, pointer.mode)
    });
    let tapped = tap.map(|t| t.target);
    let active = tapped.or(pointer.drag);
    let to = preview_destination(intent, hover, active, pending)?;
    if to == u.pos {
        return None;
    }
    // Shift held: the next stop's leg, planned from the end of the queued route round units (`route_leg`, as
    // commands.ts::addWaypointSelected orders it) and joined on. The joined route is then checked as an exact route,
    // as MapCards.tsx does for the card, so friends it crosses are not counted as turn ends.
    if pointer.stops
        && let Some(base) = waypoint_route(orders, u.id).filter(|b| !b.is_empty())
    {
        let end = *base.last().unwrap();
        let leg = if end == to {
            Some(Vec::new())
        } else {
            route_leg(view, orders, u, base, to)
        };
        if let Some(leg) = leg {
            let path = join_route(u.pos, base, &leg);
            if let Some(&last) = path.last() {
                let exact = RouteOptions {
                    exact: Some(path),
                    ..RouteOptions::player()
                };
                let preview = preview_route_with(view, orders, u.id, last, &exact);
                if preview.path.is_none() {
                    // A route of stops the planner refuses to preview (it ends on an ally or a closed city) is still
                    // drawn, as MapCards.tsx draws it, with no friends crossed.
                    let steps = crate::unit_orders::route_steps(view, u, &path_of(&exact));
                    return (!steps.is_empty()).then(|| Route {
                        from: u.pos,
                        steps: steps.iter().map(step).collect(),
                        attack: crate::intent::enemy_at(view, to),
                        confirm: tapped == Some(to),
                    });
                }
                return drawn(u, &preview, tapped == Some(to));
            }
        }
    }
    // With no tap or drag the route shown is the order as queued: a confirmed route (one of stops too) keeps its exact
    // tiles, as MapCards.tsx previews it with every order. A tap or drag shows what confirming it would order
    // (map_tap::confirmed_order: the unit's own order replaced).
    let planned = if active.is_none() {
        orders.to_vec()
    } else {
        others(orders, u.id)
    };
    let preview = crate::route::player_route(view, &planned, u.id, to);
    drawn(u, &preview, tapped == Some(to))
}

fn path_of(options: &RouteOptions) -> Vec<Hex> {
    options.exact.clone().unwrap_or_default()
}

/// The route mark for a preview, or None with no route.
fn drawn(u: &UnitView, preview: &RoutePreview, confirm: bool) -> Option<Route> {
    (preview.path.is_some() && !preview.steps.is_empty()).then(|| Route {
        from: u.pos,
        steps: preview.steps.iter().map(step).collect(),
        attack: preview.attack,
        confirm,
    })
}

fn step(s: &crate::path::PathStep) -> RouteStep {
    RouteStep {
        hex: s.hex,
        turn: s.turn,
        ends_turn: s.ends_turn,
    }
}
