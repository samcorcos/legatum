//! Core's strength totals for a visible unit, less what its owner's easier AI level takes from its
//! base strength (`legatum_core::handicap`). The view shows both, so this reads public facts only.

use legatum_core::handicap::{cut_strength, strength_change};
use legatum_core::view::UnitView;
use legatum_core::{Faction, Terrain, combat, data};

fn change(faction: Faction, u: &UnitView, shooting: bool) -> i32 {
    let stats = data::unit_stats_for(faction, u.kind);
    let base = if shooting {
        stats.ranged
    } else {
        stats.strength
    };
    strength_change(u.handicap, base)
}

pub(crate) fn attack_total(faction: Faction, u: &UnitView, hp: i32) -> i32 {
    combat::unit_attack_total(faction, u.kind, hp, u.level) + change(faction, u, false)
}

pub(crate) fn ranged_total(faction: Faction, u: &UnitView, hp: i32) -> i32 {
    combat::unit_ranged_total(faction, u.kind, hp, u.level) + change(faction, u, true)
}

pub(crate) fn defense_total(
    faction: Faction,
    u: &UnitView,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
) -> i32 {
    combat::unit_defense_total(faction, u.kind, hp, terrain, fortify, u.level)
        + change(faction, u, false)
}

/// The larger of a unit's melee and ranged strength, scaled by health.
pub(crate) fn power(u: &UnitView) -> i32 {
    cut_strength(u.handicap, u.strength.max(u.ranged)).max(0) * u.hp.clamp(0, data::UNIT_HP)
        / data::UNIT_HP
}
