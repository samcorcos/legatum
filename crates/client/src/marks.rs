//! Map data for the native renderer and helpers shared by combat and unit orders.

use crate::plan::unit_action;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, Order, UnitId};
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

/// The badge an own unit wears for the order it was given this turn (TS `PendingMark`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderMark {
    Explore,
    Move,
    Sleep,
    Heal,
    Skip,
    Found,
    Disband,
    /// A shot, or a Pillage.
    Ranged,
    Upgrade,
    /// The order will fail: the unit says so instead of drawing its line.
    Invalid,
}

/// One own unit's order badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UnitMark {
    pub unit: UnitId,
    pub mark: OrderMark,
}

/// An enemy the selected military unit could attack this turn, and how it measures up in that fight (the strength
/// cue: base, promotion, wounds and class bonus; no terrain or fortify).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StrengthMark {
    pub unit: UnitId,
    /// The enemy's strength defending against the selected unit.
    pub theirs: i32,
    /// The selected unit's strength attacking it.
    pub yours: i32,
    /// Barbarians, who spare the Celts: in plain ink, not red or green.
    pub neutral: bool,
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
