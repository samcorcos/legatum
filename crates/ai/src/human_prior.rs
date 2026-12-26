//! Empirical-Bayes human-gameplay macro priors (`#3236`).
//!
//! Fitted offline by `tools/sim/train_human_prior.py` on 96 finished 4p+ Hard
//! games (71 winning human seats, 27 losing human control seats,
//! 494 Hard AI seats in the same lobbies; 5-fold game-grouped CV AUC:
//! winning-human vs Hard AI = 0.9203,
//! winning-human vs losing-human = 0.7006).
//!
//! Design invariants:
//! - **Zero fog cheating:** depends only on turn, faction, and the candidate Tech/Item.
//! - **100% deterministic integer math:** pure `const fn` / `match` lookups, zero floats.
//! - **Privacy-safe:** contains only aggregate shrunk log-odds integer weights.

use legatum_core::Faction;
use legatum_core::types::{BuildingKind, TechId, UnitKind};

/// Early-game (`turn <= 55`, `< 6` known techs) research score bonus derived from
/// winning-human vs Hard-AI first-6-tech log-odds ratios (non-situational Era 1 techs).
pub(crate) const fn early_tech_bonus(faction: Faction, tech: TechId) -> i32 {
    if matches!(faction, Faction::Inca) && matches!(tech, TechId::Currency) {
        return 0;
    }
    let base = match tech {
        TechId::Currency => 100, // win_h=0.86 vs ai=0.47
        _ => 0,
    };
    // Winning human Mongols take Currency in 100% of wins (vs 42% Hard AI) to fund
    // Markets, Workshops, and Cataphract/Archer timing pushes.
    if matches!(faction, Faction::Mongols) && matches!(tech, TechId::Currency) {
        return base + 40;
    }
    base
}

/// Unthreatened economic building production bonus derived from winning-human vs Hard-AI
/// Empirical-Bayes log-odds ratios for Early (`turn <= 35`) and Mid (`36..=80`) windows.
/// Returns 0 for defensive buildings (Walls/AirDefence) so threat logic stays authoritative.
pub(crate) const fn building_bonus(turn: u32, building: BuildingKind, own_cities: i32) -> i32 {
    if turn <= 35 {
        match building {
            BuildingKind::Workshop => 167, // win_h=0.49 vs ai=0.14
            BuildingKind::Market => 212,   // win_h=0.37 vs ai=0.006
            BuildingKind::Library => 100,  // win_h=0.31 vs ai=0.14
            _ => 0,
        }
    } else if turn <= 80 {
        match building {
            BuildingKind::Granary => 175,    // win_h=1.9 vs ai=0.73
            BuildingKind::Workshop => 39,    // win_h=2.0 vs ai=1.6
            BuildingKind::Market => 186,     // win_h=2.7 vs ai=0.96
            BuildingKind::Library => 64,     // win_h=2.4 vs ai=1.7
            BuildingKind::Mill => 301,       // win_h=0.34 vs ai=0.02
            BuildingKind::Forge => 150,      // win_h=0.24 vs ai=0.075
            BuildingKind::University => 174, // win_h=0.13 vs ai=0.014
            BuildingKind::Roadworks if own_cities >= 3 => 383, // win_h=0.99 vs ai=0.077
            _ => 0,
        }
    } else {
        0
    }
}

/// Early/mid combined-arms unit prior derived from winning-human vs Hard-AI log-odds.
pub(crate) const fn unit_bonus(faction: Faction, turn: u32, unit: UnitKind) -> i32 {
    // Winning human Rome concentrates T1-35 hammers into Melee founders (4.25 Spearmen/seat)
    // rather than distracting early Farms/Quarries.
    if matches!(faction, Faction::Rome) && turn <= 35 && matches!(unit, UnitKind::Spearman) {
        return 140;
    }
    if turn <= 35 {
        match unit {
            UnitKind::Archer => 153, // win_h=0.48 vs ai=0.095
            _ => 0,
        }
    } else if turn <= 80 {
        match unit {
            UnitKind::Cataphract => 82,      // win_h=0.47 vs ai=0.13
            UnitKind::Phalangite => 115,     // win_h=1.0 vs ai=0.38
            UnitKind::CompositeArcher => 14, // win_h=0.28 vs ai=0.23
            UnitKind::Crossbowman => 24,     // win_h=0.17 vs ai=0.13
            _ => 0,
        }
    } else {
        0
    }
}

/// Minimum Gold reserve held back from low-ROI early tile-improvement buys (`turn <= 55`)
/// when upgradeable military units exist or Era 2 military techs are nearly ready.
/// Derived from human-win vs Hard-AI upgrade spend (global 2.2x; Rome 8.2x, 0g early buys).
pub(crate) const fn upgrade_gold_reserve(faction: Faction, turn: u32) -> i32 {
    if turn > 95 {
        return 0;
    }
    match faction {
        Faction::Rome => 180,
        Faction::Mongols => 120,
        _ => 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_priors_highlight_currency_markets_workshops_and_ranged() {
        assert!(early_tech_bonus(Faction::Switzerland, TechId::Currency) > 0);
        assert!(
            early_tech_bonus(Faction::Mongols, TechId::Currency)
                > early_tech_bonus(Faction::Switzerland, TechId::Currency)
        );
        assert!(building_bonus(25, BuildingKind::Workshop, 2) > 0);
        assert!(building_bonus(25, BuildingKind::Market, 2) > 0);
        assert!(building_bonus(55, BuildingKind::Market, 3) > 0);
        assert!(building_bonus(55, BuildingKind::Mill, 3) > 0);
        assert!(building_bonus(55, BuildingKind::Forge, 3) > 0);
        assert!(building_bonus(55, BuildingKind::Roadworks, 3) > 0);
        assert_eq!(building_bonus(55, BuildingKind::Roadworks, 2), 0);
        assert_eq!(building_bonus(25, BuildingKind::Walls, 2), 0);
        assert!(unit_bonus(Faction::Switzerland, 25, UnitKind::Archer) > 0);
        assert!(
            upgrade_gold_reserve(Faction::Rome, 40)
                > upgrade_gold_reserve(Faction::Switzerland, 40)
        );
    }
}
