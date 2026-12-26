//! State-conditioned & city-turn-normalized human-gameplay macro priors (`#3236`).
//!
//! Fitted offline by `tools/sim/train_human_prior.py` on 96 finished 4p+ Hard
//! games (71 winning human seats, 27 losing human control seats,
//! 494 Hard AI seats). Building rates are normalized per 100 city-turns in
//! T36..80 to remove survivorship/city-count confounding, and applied only to established
//! unthreatened empires (`cities >= 4`, `turn >= 40`) so openings stay focused on expansion
//! and military tempo.
//!
//! Design invariants:
//! - **Zero fog cheating:** depends only on turn, faction, city count, and candidate item.
//! - **100% deterministic integer math:** pure `const fn` lookups, zero floats.
//! - **Privacy-safe:** contains only aggregate shrunk log-odds integer weights.

use legatum_core::Faction;
use legatum_core::types::{BuildingKind, TechId};

/// Tech #4+ Currency research bonus once core foundation techs (`Irrigation`, `BronzeWorking`)
/// are known, derived from winning-human vs Hard-AI first-5-tech rates.
pub(crate) const fn currency_followup_bonus(faction: Faction, tech: TechId) -> i32 {
    if !matches!(tech, TechId::Currency) || matches!(faction, Faction::Inca | Faction::Rome) {
        return 0;
    }
    70 // win_h=0.78 vs ai=0.35
}

/// City-turn-normalized mid-game economic building bonus for established unthreatened
/// empires (`turn >= 40`, `own_cities >= 4`). Zero for defensive buildings and zero for
/// Workshop/Library (which were ~1.0x after city-turn normalization).
pub(crate) const fn established_building_bonus(
    faction: Faction,
    turn: u32,
    building: BuildingKind,
    own_cities: i32,
) -> i32 {
    if turn < 40 || turn > 95 || own_cities < 4 {
        return 0;
    }
    // Rome keeps its early-mid focus on Legionaries/Castrums until 6+ cities.
    if matches!(faction, Faction::Rome)
        && own_cities < 6
        && !matches!(building, BuildingKind::Market)
    {
        return 0;
    }
    match building {
        BuildingKind::Market => 45,     // 1.4 vs 0.69 /100ct (2.1x)
        BuildingKind::Mill => 82,       // 0.18 vs 0.014 /100ct (1.2e+01x)
        BuildingKind::University => 43, // 0.068 vs 0.01 /100ct (6.7x)
        BuildingKind::Roadworks => 109, // 0.53 vs 0.055 /100ct (9.6x)
        _ => 0,
    }
}

/// Gold reserve held back from routine non-military buys (`turn <= 95`) for Rome so
/// treasury compounds into Phalangite/Musketman veteran upgrades (winning human Rome:
/// 0g early buys & 581g upgrades <=T100 vs Hard AI 105g early buys & 66g upgrades).
/// Applied AFTER strategic-tile and Roman-melee buys so Iron/unit buys are never blocked.
pub(crate) const fn routine_buy_upgrade_reserve(faction: Faction, turn: u32) -> i32 {
    if turn > 95 {
        return 0;
    }
    match faction {
        Faction::Rome => 160,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_priors_are_zero_in_openings_and_nonzero_when_established() {
        assert!(currency_followup_bonus(Faction::Switzerland, TechId::Currency) > 0);
        assert_eq!(currency_followup_bonus(Faction::Inca, TechId::Currency), 0);
        assert_eq!(currency_followup_bonus(Faction::Rome, TechId::Currency), 0);
        // Never distracts 1-3 city openings:
        assert_eq!(
            established_building_bonus(Faction::Sparta, 25, BuildingKind::Market, 2),
            0
        );
        assert_eq!(
            established_building_bonus(Faction::Sparta, 50, BuildingKind::Roadworks, 3),
            0
        );
        // Fires on established 4+ city unthreatened empires:
        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::Market, 4) > 0);
        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::Mill, 4) > 0);
        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::University, 4) > 0);
        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::Roadworks, 4) > 0);
        // Workshop & Library are ~1.0x after city-turn normalization:
        assert_eq!(
            established_building_bonus(Faction::Germany, 55, BuildingKind::Workshop, 4),
            0
        );
        assert_eq!(
            established_building_bonus(Faction::Germany, 55, BuildingKind::Library, 4),
            0
        );
        assert_eq!(routine_buy_upgrade_reserve(Faction::Rome, 45), 160);
        assert_eq!(routine_buy_upgrade_reserve(Faction::Mongols, 45), 0);
    }
}
