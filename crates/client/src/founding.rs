//! Which units can found a city (`app/src/settlement.ts::isFounderCandidate`, `isReadyFounder`), and an empire's name
//! as the viewer may know it.

use legatum_core::view::{PlayerPublic, PlayerView, UnitView};
use legatum_core::{Faction, UnitClass, UnitKind};

/// TS `isFounderCandidate`: a Settler, or any Roman melee unit.
pub fn is_founder_candidate(view: &PlayerView, unit: &UnitView) -> bool {
    unit.kind == UnitKind::Settler
        || (view.faction_of(unit.owner) == Faction::Rome
            && legatum_core::data::unit_class(unit.kind) == Some(UnitClass::Melee))
}

/// TS `isReadyFounder`: a Settler, or a promoted Roman melee veteran at full health.
pub fn is_ready_founder(view: &PlayerView, unit: &UnitView) -> bool {
    unit.kind == UnitKind::Settler
        || (is_founder_candidate(view, unit) && unit.level >= 1 && unit.hp >= 100)
}

/// Another player's empire in a sentence: its name, or "an unknown empire" until you have met it (`empires.ts`
/// `empireIfMet`).
pub fn empire_if_met(view: &PlayerView, id: legatum_core::PlayerId) -> String {
    let unmet = |p: &PlayerPublic| p.id == id && crate::diplomacy::unmet_team(view, p.team);
    if view.players.iter().any(unmet) {
        crate::coalition::UNKNOWN_EMPIRE.into()
    } else {
        empire_of_player(view, id)
    }
}

/// `empires.ts` `empireOfPlayer`: an empire is named by its faction; the seat name is added only when a rival on
/// another team plays the same faction and the seat has a name of its own.
pub fn empire_of_player(view: &PlayerView, id: legatum_core::PlayerId) -> String {
    let Some(p) = view.players.iter().find(|p| p.id == id) else {
        return format!("Empire {}", id.0 as u32 + 1);
    };
    if p.unmet {
        return crate::coalition::UNKNOWN_EMPIRE.into();
    }
    let faction = legatum_core::data::faction_name(p.faction);
    let twin = p.twin
        || view
            .players
            .iter()
            .any(|o| o.id != p.id && o.team != p.team && !o.unmet && o.faction == p.faction);
    if twin && p.name != faction {
        format!("{faction} · {}", p.name)
    } else {
        faction.to_string()
    }
}
