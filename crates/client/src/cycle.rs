//! What successive taps on one map tile select (TS `app/src/map/tileCycle.ts`): your own units
//! (military first), then the city, whoever holds it, then other players' units (military first).
//! The native session's taps and the advisor's "Tap Bern" steps share it, so a step's tap count
//! matches what the taps do. Native differs from the web only in that aircraft are not selectable
//! on the map there.

use legatum_core::view::PlayerView;
use legatum_core::{CityId, Hex, UnitId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleEntry {
    Unit(UnitId),
    City(CityId),
}

/// The tile's selectable things in tap order. Your occupation-locked units are never selected.
pub fn tile_cycle(view: &PlayerView, hex: Hex) -> Vec<CycleEntry> {
    let units = |mine: bool| {
        let mut units: Vec<_> = view
            .units
            .iter()
            .filter(|u| u.pos == hex && (u.owner == view.me) == mine)
            .filter(|u| !mine || u.occupation_lock.is_none())
            .collect();
        // Stable, as the web's sort: military first, otherwise the view's order.
        units.sort_by_key(|u| !u.military);
        units.into_iter().map(|u| CycleEntry::Unit(u.id))
    };
    let city = view
        .cities
        .iter()
        .find(|c| c.pos == hex)
        .map(|c| CycleEntry::City(c.id));
    units(true).chain(city).chain(units(false)).collect()
}

/// What the next tap on `hex` selects from `current`: the entry after it, wrapping round, or the
/// first when the selection is not on this tile. A lone unit stays selected.
pub fn next_in_cycle(
    view: &PlayerView,
    hex: Hex,
    current: Option<CycleEntry>,
) -> Option<CycleEntry> {
    let cycle = tile_cycle(view, hex);
    match current.and_then(|c| cycle.iter().position(|e| *e == c)) {
        Some(i) => Some(cycle[(i + 1) % cycle.len()]),
        None => cycle.first().copied(),
    }
}

/// Taps on the tile still needed to select `target` from `current` (0 when it is selected or is
/// not on the tile).
pub fn taps_to(
    view: &PlayerView,
    hex: Hex,
    current: Option<CycleEntry>,
    target: CycleEntry,
) -> usize {
    let cycle = tile_cycle(view, hex);
    let Some(target) = cycle.iter().position(|e| *e == target) else {
        return 0;
    };
    match current.and_then(|c| cycle.iter().position(|e| *e == c)) {
        Some(i) => (target + cycle.len() - i) % cycle.len(),
        None => target + 1,
    }
}

/// Taps on the tile still needed to select its city from `current` (0 when it is selected or
/// there is no city there).
pub fn taps_to_city(view: &PlayerView, hex: Hex, current: Option<CycleEntry>) -> usize {
    match tile_cycle(view, hex)
        .into_iter()
        .find(|e| matches!(e, CycleEntry::City(_)))
    {
        Some(city) => taps_to(view, hex, current, city),
        None => 0,
    }
}
