//! What an empire calls a unit or a build, from the core's data tables. Mirrors `app/src/data.ts::itemName`.

use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, Faction, IndustryProject, PlayerId, ProductionItem, UnitKind};

/// A unit's name as its owner fields it ("Spartan Hoplite").
pub fn unit_name(view: &PlayerView, owner: PlayerId, kind: UnitKind) -> &'static str {
    if owner.is_barbarian() || !view.players.iter().any(|p| p.id == owner) {
        return legatum_core::data::unit_name(kind);
    }
    legatum_core::data::unit_name_for(view.faction_of(owner), kind)
}

/// TS `itemName`: a production item as `faction` calls it.
pub fn item_name(item: &ProductionItem, faction: Option<Faction>) -> String {
    use legatum_core::data::{building_name, building_name_for, unit_name, unit_name_for};
    match *item {
        ProductionItem::Project { project } => match project {
            IndustryProject::Grow => "Grow".into(),
            IndustryProject::Gold => "Gold project".into(),
            IndustryProject::Science => "Science project".into(),
            IndustryProject::Food => "Food project".into(),
        },
        ProductionItem::Improvement { improvement, .. } => {
            legatum_core::improvements::name(improvement, false).into()
        }
        ProductionItem::Unit { unit } => faction
            .map_or_else(|| unit_name(unit), |f| unit_name_for(f, unit))
            .into(),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            // A faction that renames its Walls upgrades them under that name (#2152).
            if building == BuildingKind::UpgradeWalls
                && let Some(f) = faction
                && building_name_for(f, BuildingKind::Walls) != building_name(BuildingKind::Walls)
            {
                return format!("Upgrade {}", building_name_for(f, BuildingKind::Walls));
            }
            faction
                .map_or_else(
                    || building_name(building),
                    |f| building_name_for(f, building),
                )
                .into()
        }
    }
}
