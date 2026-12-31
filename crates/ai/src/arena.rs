//! A battle cut out of the map as a small game of its own, for the searches that play fights out
//! many times. `training` cuts it from the true state, `search::joint_tactics` from a player's
//! view. The window, the hex mapping and the order mapping are shared, except that the tactical
//! search leaves upgrades out.

use legatum_core::rules::units::order_unit;
use legatum_core::state::{City, Unit};
use legatum_core::{GameState, Hex, Order};

/// The rectangle of real tiles an arena covers. Arena hexes map to real ones by an offset of
/// whole columns and an even number of rows, which keeps the odd-r layout (and every adjacency).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Window {
    pub(crate) c0: i32,
    pub(crate) r0: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl Window {
    /// The tiles within `reach` columns and rows of `centre` (plus one spare row, so the first
    /// row can be even), moved to fit inside the map.
    pub(crate) fn around(centre: Hex, reach: i32, map_width: i32, map_height: i32) -> Self {
        let (cc, cr) = centre.to_offset();
        let span = 2 * reach + 1;
        let w = span.min(map_width);
        let c0 = (cc - reach).clamp(0, map_width - w);
        let mut r0 = (cr - reach).clamp(0, (map_height - span).max(0));
        r0 -= r0 & 1;
        let h = (span + 1).min(map_height - r0);
        Self { c0, r0, w, h }
    }

    /// Whether a real hex is in the window.
    pub(crate) fn holds(&self, real: Hex) -> bool {
        let (c, r) = real.to_offset();
        c >= self.c0 && c < self.c0 + self.w && r >= self.r0 && r < self.r0 + self.h
    }

    /// The arena hex of a real one, which may lie outside the window.
    pub(crate) fn shift(&self, real: Hex) -> Hex {
        let (c, r) = real.to_offset();
        Hex::from_offset(c - self.c0, r - self.r0)
    }

    /// Move a real city in the window to arena hexes, without the grown tiles outside it.
    pub(crate) fn shift_city(&self, city: &mut City) {
        city.pos = self.shift(city.pos);
        city.grown_tiles = city
            .grown_tiles
            .iter()
            .filter(|t| self.holds(**t))
            .map(|t| self.shift(*t))
            .collect();
    }

    /// Move a real unit in the window to arena hexes. A route that leaves the window is dropped,
    /// and so is automation.
    pub(crate) fn shift_unit(&self, unit: &mut Unit) {
        unit.pos = self.shift(unit.pos);
        unit.goto = unit.goto.filter(|g| self.holds(*g)).map(|g| self.shift(g));
        if unit.path.iter().all(|p| self.holds(*p)) {
            unit.path = unit.path.iter().map(|p| self.shift(*p)).collect();
        } else {
            unit.path.clear();
            unit.path_stop_on_block = false;
        }
        unit.automation = None;
    }
}

/// The small game and where it lies on the real map.
#[derive(Clone, Debug)]
pub struct Arena {
    pub state: GameState,
    pub(crate) window: Window,
}

impl Arena {
    pub fn to_arena(&self, h: Hex) -> Option<Hex> {
        let at = self.window.shift(h);
        self.state.map.contains(at).then_some(at)
    }

    pub fn to_real(&self, h: Hex) -> Hex {
        let (c, r) = h.to_offset();
        Hex::from_offset(c + self.window.c0, r + self.window.r0)
    }

    /// A real order in arena hexes. A move out of the window is redirected (below). None for a
    /// shot at a target outside it, a unit not in the arena, and any order other than a move,
    /// shot, rest, skip or upgrade.
    pub(crate) fn order_in(&self, o: &Order) -> Option<Order> {
        Some(match o {
            // A move out of the window heads for the passable arena tile nearest its real
            // destination, so Normal's "leave the fight" stays a move away rather than a hold.
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if self.to_arena(*to).is_none() =>
            {
                Order::MoveUnit {
                    unit: *unit,
                    to: self.toward(*to)?,
                }
            }
            Order::MoveUnit { unit, to } => Order::MoveUnit {
                unit: *unit,
                to: self.to_arena(*to)?,
            },
            Order::MoveUnitPath {
                unit,
                to,
                path,
                stop_on_block,
            } => match path
                .iter()
                .map(|h| self.to_arena(*h))
                .collect::<Option<_>>()
            {
                Some(path) => Order::MoveUnitPath {
                    unit: *unit,
                    to: self.to_arena(*to)?,
                    path,
                    stop_on_block: *stop_on_block,
                },
                None => Order::MoveUnit {
                    unit: *unit,
                    to: self.to_arena(*to)?,
                },
            },
            Order::RangedAttack { unit, target } => Order::RangedAttack {
                unit: *unit,
                target: self.to_arena(*target)?,
            },
            Order::SleepUnit { .. } | Order::SkipUnit { .. } | Order::UpgradeUnit { .. } => {
                o.clone()
            }
            _ => return None,
        })
        .filter(|o| order_unit(o).is_some_and(|u| self.state.units.contains_key(&u)))
    }

    /// The passable, empty arena tile nearest a real hex outside the window.
    fn toward(&self, real: Hex) -> Option<Hex> {
        self.state
            .map
            .hexes()
            .filter(|h| self.state.map.move_cost(*h).is_some())
            .filter(|h| !self.state.units.values().any(|u| u.pos == *h))
            .min_by_key(|h| (self.to_real(*h).distance(real), *h))
    }

    /// A searched order (move, shoot, hold, rest) back in real hexes.
    pub(crate) fn order_out(&self, o: &Order) -> Order {
        match o {
            Order::MoveUnit { unit, to } => Order::MoveUnit {
                unit: *unit,
                to: self.to_real(*to),
            },
            Order::RangedAttack { unit, target } => Order::RangedAttack {
                unit: *unit,
                target: self.to_real(*target),
            },
            other => other.clone(),
        }
    }
}
