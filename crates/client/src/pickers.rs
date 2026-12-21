//! Compact rows for the production and research pickers, from what the view already holds
//! (`CityDetail::options` / `unavailable`, `ResearchView::available`), named with the core's
//! data tables. Mirrors `app/src/data.ts::itemName` for the names; the rows are the lists the
//! web's city and research panels draw (`app/src/ui/CityPanel.tsx`, `ResearchPanel.tsx`).

use legatum_core::view::PlayerView;
use legatum_core::{
    BuildingKind, CityId, Faction, IndustryProject, PlayerId, ProductionItem, TechId, UnitKind,
};
use serde::Serialize;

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

/// One picker row: what it is, what it is called, and how long it takes or why it can't.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PickerRow<T> {
    pub item: T,
    pub name: String,
    /// Turns to finish at the current rate; None when it can't finish (no income).
    pub turns: Option<i32>,
    pub cost: i32,
    /// Why it can't be chosen now; None for a row that can.
    pub blocked: Option<String>,
}

/// The city's production choices: the buildable options first (as the core orders them), then
/// the ones it cannot build yet with the reason. Empty for a city the viewer can't see into.
pub fn production_rows(view: &PlayerView, city: CityId) -> Vec<PickerRow<ProductionItem>> {
    let Some(c) = view.cities.iter().find(|c| c.id == city) else {
        return Vec::new();
    };
    let Some(detail) = c.detail.as_ref() else {
        return Vec::new();
    };
    let faction = Some(view.faction_of(c.owner));
    let options = detail.options.iter().map(|o| PickerRow {
        item: o.item,
        name: item_name(&o.item, faction),
        turns: (o.turns > 0).then_some(o.turns),
        cost: o.cost,
        blocked: o.resource_blocker.clone(),
    });
    let unavailable = detail.unavailable.iter().map(|u| PickerRow {
        item: u.item,
        name: item_name(&u.item, faction),
        turns: None,
        cost: u.cost,
        blocked: Some(u.reason.clone()),
    });
    options.chain(unavailable).collect()
}

/// The research choices: every technology the viewer can research next, with its turns, and a
/// reason on one it can't start yet ("Needs Bronze Working").
pub fn research_rows(view: &PlayerView) -> Vec<PickerRow<TechId>> {
    view.research
        .available
        .iter()
        .map(|t| {
            let missing: Vec<&str> = t
                .missing_prerequisites
                .iter()
                .chain(t.missing_foundations.iter())
                .map(|m| legatum_core::data::tech_name(*m))
                .collect();
            PickerRow {
                item: t.tech,
                name: legatum_core::data::tech_name(t.tech).into(),
                turns: t.turns,
                cost: t.cost.total,
                blocked: (!t.researchable).then(|| {
                    if missing.is_empty() {
                        "Not available yet".into()
                    } else {
                        format!("Needs {}", missing.join(", "))
                    }
                }),
            }
        })
        .collect()
}
