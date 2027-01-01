//! Which solid piece stands on the board for each unit.
use legatum_core::types::{Faction, UnitKind};

/// Every unit piece, each in the pack `unit-<name>`.
pub const PIECES: [&str; 53] = [
    "archer",
    "arquebusier",
    "artillery",
    "autonomous-armour",
    "barbarian-archer",
    "barbarian-spearman",
    "biplane",
    "bomber",
    "carrier",
    "cataphract",
    "cavalry",
    "chariot",
    "composite-archer",
    "crossbowman",
    "cuirassier",
    "drones",
    "eagle-warrior",
    "elephant",
    "fighter",
    "foot",
    "gaesatae",
    "gun",
    "horseman",
    "howitzer",
    "hoy",
    "infantry",
    "jet-bomber",
    "jet-fighter",
    "keshig",
    "landing-craft",
    "landship",
    "legionary",
    "main-battle-tank",
    "musketman",
    "panzer",
    "peltast",
    "phalangite",
    "pikeman",
    "reislaufer",
    "rider",
    "rifleman",
    "rockets",
    "scout",
    "settler",
    "ship",
    "spartan-hoplite",
    "stealth-bomber",
    "stealth-fighter",
    "tagmatic-soldier",
    "tank",
    "trench-infantry",
    "walker",
    "warakaq",
];

pub fn boat(piece: &str) -> bool {
    super::afloat::hull(piece).is_some()
}

/// The piece of a unit. `faction` is its people when this seat has met them, `raider` a barbarian, and `afloat` a land unit crossing water.
///
/// A people's own unit, or a barbarian's, stands as the common figure until it has its own: the unit's badge tells them apart.
pub fn piece(kind: UnitKind, faction: Option<Faction>, raider: bool, afloat: bool) -> &'static str {
    use UnitKind as K;
    if afloat {
        return match legatum_core::data::unit_era_tier(kind) {
            0..=2 => "ship",
            3..=4 => "hoy",
            _ => "landing-craft",
        };
    }
    match kind {
        K::Spearman if raider => return "barbarian-spearman",
        K::Archer if raider => return "barbarian-archer",
        _ => {}
    }
    match (kind, faction) {
        (K::Archer, Some(Faction::Egypt)) => return "chariot",
        (K::Knight, Some(Faction::India)) => return "elephant",
        (K::Tank, Some(Faction::Germany)) => return "panzer",
        (K::Phalangite, Some(Faction::Rome)) => return "legionary",
        (K::Archer, Some(Faction::Inca)) => return "warakaq",
        (legatum_core::data::KESHIG_KIND, Some(Faction::Mongols)) => return "keshig",
        (K::CompositeArcher, Some(Faction::Athens)) => return "peltast",
        (K::Phalangite, Some(Faction::Celts)) => return "gaesatae",
        (K::Spearman, Some(Faction::Sparta)) => return "spartan-hoplite",
        (K::Spearman, Some(Faction::Aztecs)) => return "eagle-warrior",
        (K::Pikeman, Some(Faction::Switzerland)) => return "reislaufer",
        (K::Pikeman, Some(Faction::Byzantium)) => return "tagmatic-soldier",
        _ => {}
    }
    match kind {
        K::Scout | K::HeirToTheThrone => "scout",
        K::Settler => "settler",
        K::Spearman => "foot",
        K::Phalangite => "phalangite",
        K::Pikeman => "pikeman",
        K::Archer => "archer",
        K::CompositeArcher => "composite-archer",
        K::Crossbowman => "crossbowman",
        K::Arquebusier => "arquebusier",
        K::Musketman => "musketman",
        K::Rifleman => "rifleman",
        K::TrenchInfantry => "trench-infantry",
        K::Infantry => "infantry",
        K::Horseman => "horseman",
        K::Cataphract => "cataphract",
        K::Knight => "rider",
        K::Cuirassier => "cuirassier",
        K::Cavalry => "cavalry",
        K::FieldCannon => "gun",
        K::Howitzer => "howitzer",
        K::Artillery => "artillery",
        K::RocketArtillery => "rockets",
        K::EarlyTank => "landship",
        K::Tank => "tank",
        K::MainBattleTank => "main-battle-tank",
        K::AutonomousArmour => "autonomous-armour",
        K::MechanisedInfantry => "carrier",
        K::HunterKiller => "walker",
        K::CombatDrone => "drones",
        K::Biplane => "biplane",
        K::Fighter => "fighter",
        K::Bomber => "bomber",
        K::JetFighter => "jet-fighter",
        K::JetBomber => "jet-bomber",
        K::StealthFighter => "stealth-fighter",
        K::StealthBomber => "stealth-bomber",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_unit_has_a_piece_and_every_piece_a_unit() {
        let peoples = Faction::ALL.into_iter().map(Some).chain([None]);
        let used: BTreeSet<_> = peoples
            .flat_map(|f| {
                UnitKind::ALL.map(|k| [piece(k, f, false, false), piece(k, f, false, true)])
            })
            .flatten()
            .chain(UnitKind::ALL.map(|k| piece(k, None, true, false)))
            .collect();
        assert!(used.into_iter().eq(PIECES));
    }

    #[test]
    fn only_a_peoples_own_unit_has_a_piece_of_its_own() {
        for f in Faction::ALL {
            for k in UnitKind::ALL {
                if piece(k, Some(f), false, false) != piece(k, None, false, false) {
                    assert_eq!(legatum_core::data::special_unit(f), k, "{f:?}");
                }
            }
        }
    }

    #[test]
    fn only_a_mongol_knight_is_a_keshig() {
        for k in UnitKind::ALL {
            for f in Faction::ALL.into_iter().map(Some).chain([None]) {
                let own = k == UnitKind::Knight && f == Some(Faction::Mongols);
                assert_eq!(piece(k, f, false, false) == "keshig", own, "{k:?} {f:?}");
                assert_eq!(piece(k, f, false, true), piece(k, None, true, true));
            }
        }
        assert_eq!(
            piece(UnitKind::Cataphract, Some(Faction::Mongols), false, false),
            "cataphract"
        );
        assert_eq!(piece(UnitKind::Knight, None, false, false), "rider");
        assert_eq!(
            piece(UnitKind::Knight, Some(Faction::India), false, false),
            "elephant"
        );
    }

    #[test]
    fn boats_follow_the_passenger_even_after_its_empire_advances() {
        use UnitKind::*;
        for (kind, expected) in [
            (Scout, "ship"),
            (Settler, "ship"),
            (HeirToTheThrone, "ship"),
            (Spearman, "ship"),
            (Phalangite, "ship"),
            (Pikeman, "ship"),
            (Musketman, "hoy"),
            (Rifleman, "hoy"),
            (FieldCannon, "hoy"),
            (TrenchInfantry, "landing-craft"),
            (Howitzer, "landing-craft"),
            (EarlyTank, "landing-craft"),
            (Tank, "landing-craft"),
            (Infantry, "landing-craft"),
            (MechanisedInfantry, "landing-craft"),
            (HunterKiller, "landing-craft"),
        ] {
            assert_eq!(piece(kind, None, false, true), expected, "{kind:?}");
            assert!(boat(expected));
        }
    }

    #[test]
    fn every_piece_has_a_pack_with_its_clips() {
        for name in PIECES {
            let files = crate::board::pack::files(&format!("unit-{name}"));
            let pack =
                super::super::pack::Pack::read(&files).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(pack.models[name].levels.len() >= 2, "{name}");
            let bend = pack.bend.as_ref().expect(name);
            let rows = bend.poses.len() / 12 / bend.bones as usize;
            let clips = pack.manifest["clips"].as_object().unwrap();
            assert!(clips.contains_key("fall"), "{name}");
            for (clip, c) in clips {
                let end = c["first"].as_u64().unwrap() + c["count"].as_u64().unwrap();
                assert!(end as usize <= rows, "{name} {clip}");
            }
        }
    }
}
