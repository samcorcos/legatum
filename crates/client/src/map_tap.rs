//! What a tap or click on the map does with the selected unit: select, preview a route or shot, or queue the
//! order. Mirrors `app/src/map/MapCanvas.tsx` (`touchHex` with `tapOrder`, and the mouse's right-click through
//! `commands.ts::moveSelected`) and the iPhone session's `tap` and `confirm`. A confirmed move follows the route
//! that was previewed (`route.rs`), so what the map drew is what is ordered.

use crate::intent::{PointerIntent, TapAction, TapMode, TapOrder, pointer_intent, tap_order};
use crate::marks::others;
use crate::route::player_route;
use crate::unit_orders::{may_shoot, shoots_on_tap};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, Order};
use serde::Serialize;

/// What the tap does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum MapTap {
    /// Select what stands on the tile (the shell cycles through it).
    Select,
    /// Show the route or the shot; a second tap on the tile confirms.
    Preview { order: TapOrder },
    /// No route leads there.
    Unreachable,
    /// A unit or city of a team at Peace: the shell asks about War first.
    Peaceful,
    /// The unit may not shoot this turn.
    NoShot,
    /// Queue this order.
    Order { order: Order },
    /// A direct order on the unit's own tile: drop its order.
    Clear,
}

/// A tap on `hex` with `unit` selected (None: no own unit) and `previous` waiting for its second tap. `now` orders at
/// once, as a right-click does: own units and cities are then places to go, never selected.
#[allow(clippy::too_many_arguments)]
pub fn map_tap(
    view: &PlayerView,
    orders: &[Order],
    unit: Option<&UnitView>,
    previous: Option<&TapOrder>,
    seat: u8,
    mode: TapMode,
    hex: Hex,
    now: bool,
) -> MapTap {
    let Some(unit) = unit.filter(|u| u.owner == view.me && !view.finished) else {
        return MapTap::Select;
    };
    let context = |mode| TapOrder {
        unit: unit.id,
        seat,
        turn: view.turn,
        mode,
        target: hex,
    };
    let decide = |mode, ok: &dyn Fn() -> MapTap| {
        if now {
            return if hex == unit.pos { MapTap::Clear } else { ok() };
        }
        match tap_order(previous, Some(context(mode)), Some(unit.pos), hex) {
            TapAction::Select => MapTap::Select,
            TapAction::Preview { order } => match ok() {
                MapTap::Order { .. } => MapTap::Preview { order },
                refused => refused,
            },
            TapAction::Confirm { .. } => ok(),
        }
    };
    // A unit that fights only at range shoots what it can hit, as in ranged mode.
    if mode == TapMode::Ranged || (mode == TapMode::Normal && shoots_on_tap(view, unit, hex)) {
        if hex == unit.pos {
            return MapTap::Select;
        }
        if !may_shoot(view, unit) {
            return MapTap::NoShot;
        }
        return decide(TapMode::Ranged, &|| MapTap::Order {
            order: Order::RangedAttack {
                unit: unit.id,
                target: hex,
            },
        });
    }
    let mode = if now { TapMode::Move } else { mode };
    match pointer_intent(view, Some(unit), hex, mode) {
        PointerIntent::Select => MapTap::Select,
        PointerIntent::Peaceful => MapTap::Peaceful,
        // A civilian's right-click on a unit of another team orders the move there, as `moveSelected` does on the
        // ordinary map (a civilian never attacks, so the tile is only a place to go): along the planned route, or as a
        // plain move when none leads there, for the core to judge. A tap selects that unit.
        PointerIntent::None if now && hex != unit.pos && !unit.military => MapTap::Order {
            order: confirmed_order(view, orders, &context(mode)).unwrap_or(Order::MoveUnit {
                unit: unit.id,
                to: hex,
            }),
        },
        PointerIntent::None if hex != unit.pos => MapTap::Select,
        PointerIntent::None if !now => MapTap::Select,
        _ => decide(mode, &|| {
            confirmed_order(view, orders, &context(mode))
                .map_or(MapTap::Unreachable, |order| MapTap::Order { order })
        }),
    }
}

/// The order a confirmed tap queues: a shot, or a move along the previewed route (TS `commands.ts::moveSelected`:
/// planned round known enemy reach and through friends sure to clear their tile, and a route of more than one step
/// is followed as previewed). None when no route leads there.
pub fn confirmed_order(view: &PlayerView, orders: &[Order], tap: &TapOrder) -> Option<Order> {
    if tap.mode == TapMode::Ranged {
        return Some(Order::RangedAttack {
            unit: tap.unit,
            target: tap.target,
        });
    }
    let path = player_route(view, &others(orders, tap.unit), tap.unit, tap.target).path?;
    Some(if path.len() > 1 {
        Order::MoveUnitPath {
            unit: tap.unit,
            to: tap.target,
            path,
            stop_on_block: false,
        }
    } else {
        Order::MoveUnit {
            unit: tap.unit,
            to: tap.target,
        }
    })
}
