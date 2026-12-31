//! What a tap or hover on a tile means, and when a second tap confirms. Mirrors
//! `app/src/map/intent.ts::pointerIntent` (with `commands.ts::enemyAt` and
//! `diplomacy.ts::peacefulAt`) and `app/src/map/tapOrders.ts` (`tapOrder`).

use crate::rel::{at_war, team_of};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, UnitId};
use serde::{Deserialize, Serialize};

/// TS `PointerIntent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PointerIntent {
    /// The tile holds the player's own unit or city (other than the selected unit): selecting it.
    Select,
    /// The selected unit would move there.
    Move,
    /// The selected military unit would attack the enemy there.
    Attack,
    /// A unit or city of a team at Peace: a military unit must declare War to attack it.
    Peaceful,
    /// Nothing to preview (no own unit selected, the unit's own tile, ranged targeting).
    None,
}

/// How the map reads taps (TS `'normal' | 'ranged' | 'move'`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TapMode {
    #[default]
    Normal,
    Ranged,
    Move,
}

/// TS `enemyAt`: a city or unit at War on the tile, that a move there attacks. A city at Peace is asked
/// about first, even with an enemy's guard in it.
pub fn enemy_at(view: &PlayerView, h: Hex) -> bool {
    match view.cities.iter().find(|c| c.pos == h) {
        Some(c) if at_war(view, c.owner) => true,
        Some(_) if peaceful_at(view, h) => false,
        _ => view
            .units
            .iter()
            .any(|u| u.pos == h && at_war(view, u.owner)),
    }
}

/// TS `peacefulAt`: a unit or city of another team not at War on the tile. In a city only its owner
/// counts: another empire's guard gives way (`rel::guard_gives_way`).
pub fn peaceful_at(view: &PlayerView, h: Hex) -> bool {
    let peaceful =
        |owner| team_of(view, owner).is_some_and(|t| t != view.team) && !at_war(view, owner);
    match view.cities.iter().find(|c| c.pos == h) {
        Some(c) => peaceful(c.owner),
        None => view.units.iter().any(|u| u.pos == h && peaceful(u.owner)),
    }
}

/// TS `pointerIntent`.
pub fn pointer_intent(
    view: &PlayerView,
    selected: Option<&UnitView>,
    hex: Hex,
    mode: TapMode,
) -> PointerIntent {
    let own_unit = view
        .units
        .iter()
        .any(|u| u.owner == view.me && u.pos == hex && Some(u.id) != selected.map(|s| s.id));
    let own_city = view
        .cities
        .iter()
        .any(|c| c.owner == view.me && c.pos == hex);
    let Some(selected) = selected.filter(|s| s.owner == view.me) else {
        return if own_unit || own_city {
            PointerIntent::Select
        } else {
            PointerIntent::None
        };
    };
    if mode == TapMode::Ranged {
        return PointerIntent::None;
    }
    if own_unit && mode != TapMode::Move {
        return PointerIntent::Select;
    }
    if selected.pos == hex {
        return PointerIntent::None;
    }
    if enemy_at(view, hex) {
        return if selected.military {
            PointerIntent::Attack
        } else {
            PointerIntent::None
        };
    }
    if peaceful_at(view, hex) {
        return if selected.military {
            PointerIntent::Peaceful
        } else {
            PointerIntent::None
        };
    }
    if (own_unit || own_city) && mode != TapMode::Move {
        return PointerIntent::Select;
    }
    PointerIntent::Move
}

/// An uncommitted preview: it belongs to one unit, seat, turn and mode (TS `TapOrder`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TapOrder {
    pub unit: UnitId,
    pub seat: u8,
    pub turn: u32,
    pub mode: TapMode,
    pub target: Hex,
}

/// What a tap does (TS `tapOrder` result).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum TapAction {
    /// Select what is there (the unit's own tile, or no unit selected).
    Select,
    /// Show the route to the target; a second tap on it confirms.
    Preview { order: TapOrder },
    /// The same target was tapped again: queue the order.
    Confirm { order: TapOrder },
}

/// TS `tapOrder`: selecting the unit's own tile cycles selection; a different destination always
/// starts a new preview; the same one, in the same context, confirms. `context` is the order
/// with no target yet (None with no own unit selected).
pub fn tap_order(
    previous: Option<&TapOrder>,
    context: Option<TapOrder>,
    origin: Option<Hex>,
    target: Hex,
) -> TapAction {
    let (Some(context), Some(origin)) = (context, origin) else {
        return TapAction::Select;
    };
    if origin == target {
        return TapAction::Select;
    }
    let order = TapOrder { target, ..context };
    let same = previous.is_some_and(|p| {
        p.unit == context.unit
            && p.seat == context.seat
            && p.turn == context.turn
            && p.mode == context.mode
            && p.target == target
    });
    if same {
        TapAction::Confirm { order }
    } else {
        TapAction::Preview { order }
    }
}
