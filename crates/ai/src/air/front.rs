//! Where enemy aircraft are known to be, and the own cities a Fighter guard should stand in.
//!
//! Rival hangars are hidden, so the evidence is what this empire has seen: an aircraft in a
//! hangar in sight, or one named in a battle report (`PlayerView::air_sightings`,
//! `air_contacts`). A rival with that evidence is a threat while we are at War with it, or,
//! with no such war, while one of its known cities stands within Bomber reach of one of ours.
use legatum_core::view::CityView;
use legatum_core::{CityId, PlayerId, PlayerView, TechId, UnitKind, data, eras};
use std::collections::BTreeSet;

/// A battle report older than this no longer counts as evidence of aircraft.
const EVIDENCE_TURNS: u32 = 40;

pub(crate) struct Front {
    /// Own cities a guard may stand in, the one nearest the threat first: each is within a
    /// Fighter's guard radius of an own city the threat can strike.
    pub bases: Vec<CityId>,
}

/// How far `rival`'s strike aircraft reach from a city, from what is public or was seen.
fn reach(view: &PlayerView, rival: PlayerId) -> i32 {
    let era = view.era_of(rival);
    let seen = |kind: UnitKind| {
        view.air_sightings
            .iter()
            .any(|a| a.owner == rival && a.kind == kind)
            || view
                .air_contacts
                .iter()
                .any(|a| a.owner == rival && a.kind == Some(kind))
    };
    if era >= eras::LAST_ERA || seen(UnitKind::StealthBomber) {
        data::STEALTH_BOMBER_RANGE
    } else if era >= data::era_index(TechId::JetEngines) - 1 || seen(UnitKind::JetBomber) {
        data::JET_BOMBER_RANGE
    } else {
        data::BOMBER_RANGE
    }
}

fn hostile(view: &PlayerView, p: PlayerId) -> bool {
    !p.is_barbarian() && !view.same_team(view.me, p) && !view.allied(view.me, p)
}

/// The rivals known to base aircraft that threaten us (see the module comment). With
/// `by_era` (`air_front_era`) a rival whose public era is Air Power's or later counts as
/// basing aircraft without having been seen to.
fn threats(view: &PlayerView, by_era: bool) -> Vec<PlayerId> {
    let mut seen: BTreeSet<PlayerId> = view.air_sightings.iter().map(|a| a.owner).collect();
    seen.extend(
        view.air_contacts
            .iter()
            .filter(|a| a.turn + EVIDENCE_TURNS >= view.turn)
            .map(|a| a.owner),
    );
    if by_era {
        let air_power = eras::era_of_tech(TechId::AirPower);
        seen.extend(
            view.players
                .iter()
                .filter(|p| p.alive && view.era_of(p.id) >= air_power)
                .map(|p| p.id),
        );
    }
    seen.retain(|p| hostile(view, *p));
    let at_war: Vec<PlayerId> = seen
        .iter()
        .copied()
        .filter(|p| view.at_war(view.me, *p))
        .collect();
    if !at_war.is_empty() {
        return at_war;
    }
    seen.into_iter()
        .filter(|p| {
            let reach = reach(view, *p);
            view.cities.iter().filter(|c| c.owner == *p).any(|c| {
                view.cities
                    .iter()
                    .any(|own| own.owner == view.me && own.pos.distance(c.pos) <= reach)
            })
        })
        .collect()
}

/// A city an enemy ground unit stands beside: a guard based there is lost with it.
fn about_to_fall(view: &PlayerView, city: &CityView) -> bool {
    view.units.iter().any(|u| {
        u.military
            && view.at_war(view.me, u.owner)
            && u.pos.distance(city.pos) <= 1
            && data::unit_class(u.kind) != Some(legatum_core::UnitClass::Air)
            && data::unit_stats(u.kind).ranged == 0
    })
}

/// The guard front, or none without evidence of threatening aircraft.
pub(crate) fn front(view: &PlayerView, by_era: bool) -> Option<Front> {
    let threats = threats(view, by_era);
    if threats.is_empty() {
        return None;
    }
    // Distance from a tile to the nearest known city of a threat, and whether it is in reach.
    let near = |pos: legatum_core::Hex| {
        view.cities
            .iter()
            .filter(|c| threats.contains(&c.owner))
            .map(|c| {
                (
                    c.pos.distance(pos),
                    c.pos.distance(pos) <= reach(view, c.owner),
                )
            })
            .min()
    };
    let own: Vec<&CityView> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let struck: Vec<legatum_core::Hex> = own
        .iter()
        .filter(|c| near(c.pos).is_some_and(|(_, in_reach)| in_reach))
        .map(|c| c.pos)
        .collect();
    let mut bases: Vec<(i32, CityId)> = own
        .iter()
        .filter(|c| {
            struck
                .iter()
                .any(|t| t.distance(c.pos) <= data::FIGHTER_RANGE)
        })
        .filter(|c| !about_to_fall(view, c))
        .filter_map(|c| Some((near(c.pos)?.0, c.id)))
        .collect();
    bases.sort();
    if std::env::var("AIR_FRONT_TRACE").is_ok() {
        eprintln!(
            "AFT T{} P{} threats={:?} struck={} bases={:?} sight={} contacts={:?}",
            view.turn,
            view.me.0,
            threats,
            struck.len(),
            bases,
            view.air_sightings.len(),
            view.air_contacts
                .iter()
                .map(|a| (a.owner.0, a.turn, a.kind))
                .collect::<Vec<_>>()
        );
    }
    (!bases.is_empty()).then(|| Front {
        bases: bases.into_iter().map(|b| b.1).collect(),
    })
}

/// A Fighter that guards well: not the Biplane, which guards two tiles and loses to a Bomber.
pub(crate) fn is_guard(kind: UnitKind) -> bool {
    data::is_fighter(kind) && kind != UnitKind::Biplane
}
