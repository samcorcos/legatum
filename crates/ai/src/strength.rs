//! Core's strength totals for a visible unit, less what its owner's easier AI level takes from its
//! base strength (`legatum_core::handicap`). The view shows both, so this reads public facts only.

use legatum_core::experiments::FactionRuleSet;
use legatum_core::handicap::{cut_strength, strength_change};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Faction, Terrain, combat, data};

/// Faction rules for visible-unit strength estimates (ablation switches are not read).
pub(crate) fn rules(_view: &PlayerView) -> FactionRuleSet {
    FactionRuleSet::EMPTY
}

fn change(faction: Faction, u: &UnitView, shooting: bool) -> i32 {
    let stats = data::unit_stats_for(faction, u.kind);
    let base = if shooting {
        stats.ranged
    } else {
        stats.strength
    };
    strength_change(u.handicap, base)
}

pub(crate) fn attack_total(view: &PlayerView, faction: Faction, u: &UnitView, hp: i32) -> i32 {
    combat::unit_attack_total_rules(rules(view), faction, faction, u.kind, hp, u.level)
        + change(faction, u, false)
}

pub(crate) fn ranged_total(view: &PlayerView, faction: Faction, u: &UnitView, hp: i32) -> i32 {
    combat::unit_ranged_total_rules(rules(view), faction, faction, u.kind, hp, u.level)
        + change(faction, u, true)
}

pub(crate) fn defense_total(
    view: &PlayerView,
    faction: Faction,
    u: &UnitView,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
) -> i32 {
    combat::unit_defense_total_rules(
        rules(view),
        faction,
        faction,
        u.kind,
        hp,
        terrain,
        fortify,
        u.level,
    ) + change(faction, u, false)
}

/// The larger of a unit's melee and ranged strength, scaled by health.
pub(crate) fn power(u: &UnitView) -> i32 {
    cut_strength(u.handicap, u.strength.max(u.ranged)).max(0) * u.hp.clamp(0, data::UNIT_HP)
        / data::UNIT_HP
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder};
    use legatum_core::{Hex, UnitKind};

    #[test]
    fn a_russian_soldier_counts_at_its_conscription_strength() {
        let view = ViewBuilder::new(20, 20)
            .faction(Faction::Russia)
            .unit(1, ME, UnitKind::Spearman, Hex::from_offset(5, 5))
            .build();
        assert_eq!(
            attack_total(&view, Faction::Russia, &view.units[0], data::UNIT_HP),
            16
        );
    }
}
