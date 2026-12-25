//! The web's names of its engraved icons (`app/src/data.ts`): `unitIconName`, `buildingIconName` and `itemIcon`. The map
//! and the native screens draw them from `icons/<name>.svg`.

use legatum_core::types::ImprovementKind;
use legatum_core::{BuildingKind, Faction, IndustryProject, ProductionItem, UnitKind};

/// `unitIconName`: the engraved glyph of a unit (`FACTION_UNIT_ICON` for faction pieces).
pub fn unit_icon(kind: UnitKind, faction: Option<Faction>) -> String {
    use Faction as F;
    use UnitKind as K;
    let special = match (faction, kind) {
        (Some(F::Byzantium), K::Pikeman) => Some("unit-tagmatic"),
        (Some(F::Rome), K::Phalangite) => Some("unit-legionary"),
        (Some(F::Mongols), K::Cataphract) => Some("unit-keshig"),
        (Some(F::Sparta), K::Spearman) => Some("unit-spartanhoplite"),
        (Some(F::Aztecs), K::Spearman) => Some("unit-eaglewarrior"),
        (Some(F::Egypt), K::Archer) => Some("unit-chariot-archer"),
        (Some(F::Celts), K::Phalangite) => Some("unit-gaesatae"),
        (Some(F::Athens), K::CompositeArcher) => Some("unit-peltast"),
        (Some(F::India), K::Knight) => Some("unit-warelephant"),
        (Some(F::Switzerland), K::Pikeman) => Some("unit-reislaufer"),
        (Some(F::Germany), K::Tank) => Some("unit-panzer"),
        (Some(F::Inca), K::Archer) => Some("unit-archer"),
        _ => None,
    };
    special
        .map(str::to_string)
        .unwrap_or_else(|| format!("unit-{}", format!("{kind:?}").to_lowercase()))
}

/// `buildingIconName`: a building's icon, its people's own replacement of it included.
pub fn building_icon(b: BuildingKind, faction: Option<Faction>) -> String {
    use BuildingKind as B;
    use Faction as F;
    let b = if b == B::UpgradeWalls { B::Walls } else { b };
    let special = match (faction, b) {
        (Some(F::Switzerland), B::Walls) => Some("building-alpineredoubt"),
        (Some(F::Germany), B::Forge) => Some("building-foundry"),
        (Some(F::Athens), B::Library) => Some("building-lyceum"),
        (Some(F::India), B::Market) => Some("building-market-india"),
        (Some(F::Egypt), B::Granary) => Some("building-royalgranary"),
        (Some(F::Rome), B::Walls) => Some("building-castrum"),
        (Some(F::Inca), B::Roadworks) => Some("building-roadworks"),
        _ => None,
    };
    special
        .map(str::to_string)
        .unwrap_or_else(|| format!("building-{}", format!("{b:?}").to_lowercase()))
}

/// `itemIcon`: a production item's icon.
pub fn item_icon(item: &ProductionItem, faction: Option<Faction>) -> String {
    match item {
        ProductionItem::Improvement { improvement, .. } => {
            let name = match improvement {
                ImprovementKind::LumberMill => "lumbermill".to_string(),
                other => format!("{other:?}").to_lowercase(),
            };
            format!("improvement-{name}")
        }
        ProductionItem::Wonder { building, .. } | ProductionItem::Building { building } => {
            building_icon(*building, faction)
        }
        ProductionItem::Unit { unit } => unit_icon(*unit, faction),
        ProductionItem::Project { project } => match project {
            IndustryProject::Grow => "yield-food".to_string(),
            p => format!("yield-{}", format!("{p:?}").to_lowercase()),
        },
    }
}
