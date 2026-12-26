//! Which solid piece stands on the board for each unit.
use legatum_core::types::{Faction, UnitKind};

/// Every unit piece, each in the pack `unit-<name>`.
pub const PIECES: [&str; 50] = [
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
    "infantry",
    "jet-bomber",
    "jet-fighter",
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

/// The piece of a unit. `faction` is its people when this seat has met them, `raider` a barbarian, and `afloat` a land unit crossing water.
///
/// A people's own unit, or a barbarian's, stands as the common figure until it has its own: the unit's badge tells them apart.
pub fn piece(kind: UnitKind, faction: Option<Faction>, raider: bool, afloat: bool) -> &'static str {
    use UnitKind as K;
    if afloat {
        return "ship";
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

    /// The packs are not in Git, so they are read only where they have been built.
    #[test]
    fn built_packs_read_back_with_their_clips() {
        let board =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/map-gpu/board");
        for name in PIECES {
            let Ok(files) = std::fs::read_dir(board.join(format!("unit-{name}"))) else {
                continue;
            };
            let files = files
                .map(|f| f.unwrap().path())
                .map(|f| {
                    let name = f.file_name().unwrap().to_str().unwrap().to_owned();
                    (name, std::fs::read(&f).unwrap())
                })
                .collect();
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
