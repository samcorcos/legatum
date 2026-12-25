//! Why a unit can't found a city where it stands, as a typed answer each UI words itself.
//! Mirrors `app/src/settlement.ts` (`foundCityUnitBlocker`, `foundCityBlocker`,
//! `isFounderCandidate`, `isReadyFounder`) over the core's `settlement::site_blocker`.

use legatum_core::settlement::{SiteBlocker, site_blocker};
use legatum_core::view::{PlayerPublic, PlayerView, UnitView};
use legatum_core::{Faction, UnitClass, UnitKind};
use serde::Serialize;

/// Why Found City is refused for a unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum FoundBlocker {
    /// Only Settlers, and Roman melee veterans, found cities.
    NotAFounder,
    /// A Roman melee unit must earn its first promotion first.
    NeedsPromotion,
    /// A Roman melee veteran must be at full health (`hp` of 100 now).
    NeedsFullHealth { hp: i32 },
    /// The tile is not a legal city site (the core's reason).
    Site { blocker: SiteBlocker },
}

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

/// TS `foundCityUnitBlocker`: None when the unit may found a city where it stands. A site where
/// a founding failed before is not refused (the clash may have been transient).
pub fn found_city_blocker(view: &PlayerView, unit: &UnitView) -> Option<FoundBlocker> {
    if !is_founder_candidate(view, unit) {
        return Some(FoundBlocker::NotAFounder);
    }
    if unit.kind != UnitKind::Settler {
        if unit.level < 1 {
            return Some(FoundBlocker::NeedsPromotion);
        }
        if unit.hp < 100 {
            return Some(FoundBlocker::NeedsFullHealth { hp: unit.hp });
        }
    }
    match site_blocker(view, unit.pos) {
        None | Some(SiteBlocker::FailedBefore) => None,
        Some(blocker) => Some(FoundBlocker::Site { blocker }),
    }
}

/// The web's short sentence for a blocker (TS `foundCityUnitBlocker(view, unit, brief)` and
/// `foundCityBlocker`), for surfaces that show the same words. A foreign tile names the empire
/// by its leader's player name here, where the web names the empire.
pub fn found_blocker_text(view: &PlayerView, blocker: &FoundBlocker, brief: bool) -> String {
    match blocker {
        FoundBlocker::NotAFounder => "Only Settlers or Roman melee veterans found cities.".into(),
        FoundBlocker::NeedsPromotion if brief => "Needs promotion".into(),
        FoundBlocker::NeedsPromotion => {
            "To found a city, this unit must first earn a promotion.".into()
        }
        FoundBlocker::NeedsFullHealth { .. } if brief => "Needs full health".into(),
        FoundBlocker::NeedsFullHealth { hp } => {
            format!("Needs full health: {hp}/100. Heal before founding.")
        }
        FoundBlocker::Site { blocker } => match blocker {
            SiteBlocker::CityTooClose => "Too close to another city to found one here".into(),
            SiteBlocker::Unexplored | SiteBlocker::Water(_) | SiteBlocker::Impassable(_) => {
                "Cities can only be founded on passable land.".into()
            }
            SiteBlocker::Wonder(_) => "A natural wonder occupies this tile.".into(),
            SiteBlocker::Foreign(owner) => {
                let empire = empire_if_met(view, *owner);
                if brief {
                    format!("This tile belongs to {empire}")
                } else {
                    format!(
                        "This tile belongs to {empire}: found cities on land you or nobody owns."
                    )
                }
            }
            SiteBlocker::TooClose { city, distance, .. } => {
                let gap = legatum_core::data::min_city_gap_rules(
                    view.rule_experiments.faction_rules_off,
                    view.faction_of(view.me),
                );
                let reason = if *distance == 0 {
                    format!("{city} already stands here")
                } else {
                    format!("Too close to {city}")
                };
                if brief {
                    reason
                } else if *distance == 0 {
                    format!(
                        "{reason}. Move it to a tile at least {} tiles away. The Best spot is a good choice.",
                        gap + 1
                    )
                } else {
                    format!("{reason}: cities must be at least {} tiles apart.", gap + 1)
                }
            }
            SiteBlocker::FailedBefore => String::new(),
        },
    }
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
    let faction = legatum_core::data::faction_name(p.faction);
    let twin = view
        .players
        .iter()
        .any(|o| o.id != p.id && o.team != p.team && o.faction == p.faction);
    if twin && p.name != faction {
        format!("{faction} · {}", p.name)
    } else {
        faction.to_string()
    }
}
