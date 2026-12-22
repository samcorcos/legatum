//! Which of the viewer's team's cities are under attack, or have an enemy army closing on them: the rings the world
//! map draws round them. Mirrors the classification in `app/src/siege.ts` `citiesUnderAttack` (with
//! `hostileUnits` and `strikeMode`); the capture forecast and the alarm's words are not ported yet.
//!
//! Last turn's hits come from the view's own `attacked_last_turn` (the web adds the turn report's hits, which say the
//! same for the turn just resolved).

use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{CityId, Faction, Hex, PlayerId, UnitKind};
use serde::Serialize;

use crate::rel::at_war;

/// An enemy army this close to a city (and not yet beside it) raises the early warning (TS `APPROACH_RANGE`).
pub const APPROACH_RANGE: i32 = 3;
/// Enemies in the army needed for the early warning (TS `ARMY_SIZE`).
pub const ARMY_SIZE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AlarmKind {
    /// Hit last turn, or an enemy can strike it next turn.
    Attack,
    /// An army of one empire within `APPROACH_RANGE`, not yet beside it.
    Approach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CityAlarm {
    pub city: CityId,
    pub at: Hex,
    pub kind: AlarmKind,
}

/// TS `isThreat`: at War, except barbarians when they spare the viewer (the Celts).
fn is_threat(view: &PlayerView, owner: PlayerId) -> bool {
    at_war(view, owner) && !(owner.is_barbarian() && view.faction_of(view.me) == Faction::Celts)
}

fn team_ids(view: &PlayerView) -> Vec<PlayerId> {
    view.players
        .iter()
        .filter(|p| p.team == view.team)
        .map(|p| p.id)
        .collect()
}

/// TS `hostileUnits`: visible military units that can strike this team's cities (scouts are no army).
fn hostile_units(view: &PlayerView) -> Vec<&UnitView> {
    let ours = team_ids(view);
    view.units
        .iter()
        .filter(|u| {
            u.military
                && u.kind != UnitKind::Scout
                && u.hp > 0
                && !ours.contains(&u.owner)
                && is_threat(view, u.owner)
        })
        .collect()
}

/// TS `strikeMode(...) !== null`: ranged from within its range, or melee beside it.
fn can_strike(u: &UnitView, at: Hex) -> bool {
    let d = u.pos.distance(at);
    let ranged = u.ranged > 0
        && d <= u.range.max(1)
        && !(d == 1 && legatum_core::data::attacks_in_melee(u.kind));
    ranged || (d == 1 && u.strength > 0)
}

/// One alarm per team city that was hit last turn or can be struck next turn, then an early warning for each other
/// city an enemy army (two or more of one empire) is closing on. In the view's city order.
pub fn city_alarms(view: &PlayerView) -> Vec<CityAlarm> {
    let me_alive = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .is_none_or(|p| p.alive);
    if view.finished || !me_alive {
        return Vec::new();
    }
    let ours = team_ids(view);
    let hostile_all = hostile_units(view);
    let mut out = Vec::new();
    for city in view.cities.iter() {
        if !ours.contains(&city.owner) {
            continue;
        }
        // Raiders never strike a city whose Walls can fire, so they raise no alarm there.
        let walled = city.walls_max_hp > 0 && city.hp > 0;
        let hostile: Vec<&UnitView> = hostile_all
            .iter()
            .copied()
            .filter(|u| !(walled && u.owner.is_barbarian()))
            .collect();
        let attacked = city.detail.as_ref().is_some_and(|d| d.attacked_last_turn);
        if attacked || hostile.iter().any(|u| can_strike(u, city.pos)) {
            out.push(CityAlarm {
                city: city.id,
                at: city.pos,
                kind: AlarmKind::Attack,
            });
            continue;
        }
        // Nobody can strike it: every hostile unit near it is on its way.
        let mut by_owner: Vec<(PlayerId, usize)> = Vec::new();
        for u in hostile
            .iter()
            .filter(|u| u.pos.distance(city.pos) <= APPROACH_RANGE)
        {
            match by_owner.iter_mut().find(|(o, _)| *o == u.owner) {
                Some((_, n)) => *n += 1,
                None => by_owner.push((u.owner, 1)),
            }
        }
        if by_owner.iter().any(|(_, n)| *n >= ARMY_SIZE) {
            out.push(CityAlarm {
                city: city.id,
                at: city.pos,
                kind: AlarmKind::Approach,
            });
        }
    }
    out
}
