//! Units that walled-city fire destroys before anyone moves, and the two ways such a unit still
//! acts: a last ranged shot, or an upgrade that saves it. Mirrors `app/src/cityFire.ts`
//! (`cityFireOnUnit`, `cityFireIsLethal`, `upgradeSaves`) and `app/src/rangedTargets.ts`
//! (`hasRangedShot`) with `app/src/los.ts::shotBlockReason`, on the core's
//! `forecast::city_strike_target`, `forecast::forecast_city_strike` and `los::blocker`.

use crate::rel::{at_war, can_enter};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{CityId, Hex, TechId, Terrain, UnitClass};

/// The walled enemy cities that fire at `unit` this turn before anyone moves, with the damage
/// (capped at its health). Empty for a civilian or another empire's unit.
pub fn city_fire_on_unit(view: &PlayerView, unit: &UnitView) -> Vec<(CityId, i32)> {
    let fires_at = |c: &legatum_core::view::CityView| {
        (1..=2).contains(&c.pos.distance(unit.pos))
            && view.is_threat(view.me, c.owner)
            && legatum_core::combat::city_can_fire(c.walls, c.hp)
    };
    if !unit.military || unit.owner != view.me || !view.cities.iter().any(fires_at) {
        return Vec::new();
    }
    shots(view, unit)
}

/// `Game::city_fire_on_unit` in the wasm crate: every city whose target is `unit`.
fn shots(view: &PlayerView, unit: &UnitView) -> Vec<(CityId, i32)> {
    use legatum_core::forecast::{city_strike_target, forecast_city_strike};
    view.cities
        .iter()
        .filter(|c| city_strike_target(view, c) == Some(unit.id))
        .filter_map(|c| {
            let f = forecast_city_strike(view, c, unit, unit.pos)?;
            Some((c.id, f.damage.min(unit.hp.max(0))))
        })
        .collect()
}

/// City fire this turn destroys `unit` where it stands.
pub fn city_fire_is_lethal(view: &PlayerView, unit: &UnitView) -> bool {
    let shots = city_fire_on_unit(view, unit);
    !shots.is_empty() && shots.iter().map(|(_, d)| d).sum::<i32>() >= unit.hp
}

/// A doomed unit whose engine-legal upgrade survives the shots (upgrades resolve before the
/// ranged phase and the shot uses the new kind's defence), counting Rome's Castrum heal.
pub fn upgrade_saves(view: &PlayerView, unit: &UnitView) -> bool {
    if !city_fire_is_lethal(view, unit) {
        return false;
    }
    let Some(to) = unit
        .upgrade_to
        .or_else(|| legatum_core::data::unit_stats(unit.kind).upgrades_to)
    else {
        return false;
    };
    if unit.upgrade_cost.is_none() || unit.upgrade_supply_blocker.is_some() {
        return false;
    }
    let castrum = view.faction_of(unit.owner) == legatum_core::Faction::Rome
        && legatum_core::data::unit_class(unit.kind) == Some(UnitClass::Melee)
        && view.cities.iter().any(|c| {
            c.owner == unit.owner
                && c.pos == unit.pos
                && c.detail
                    .as_ref()
                    .is_some_and(|d| d.buildings.contains(&legatum_core::BuildingKind::Walls))
        });
    let mut upgraded = unit.clone();
    upgraded.kind = to;
    if castrum {
        upgraded.hp = (unit.hp + 50).min(100);
    }
    let mut after = view.clone();
    for u in after.units.iter_mut() {
        if u.id == unit.id {
            *u = upgraded.clone();
        }
    }
    let damage: i32 = shots(&after, &upgraded).iter().map(|(_, d)| d).sum();
    damage < upgraded.hp
}

/// TS `canShoot`: the viewer's ranged unit with moves, not holding a city down, not embarked,
/// standing where it may be.
pub(crate) fn can_shoot(view: &PlayerView, unit: &UnitView) -> bool {
    if unit.owner != view.me
        || unit.ranged <= 0
        || unit.moves_left <= 0
        || unit.occupation_lock.is_some()
    {
        return false;
    }
    view.tile(unit.pos).is_some_and(|t| {
        !matches!(t.terrain, Some(Terrain::Coast | Terrain::Ocean))
            && can_enter(view, unit.kind, t.owner, false)
    })
}

/// TS `hasRangedShot`: the unit can make a ranged attack this turn at a target at War in sight,
/// in range, with a clear line (`shotBlockReason` is null). An empty city whose last population no
/// shot can kill is no target.
pub fn has_ranged_shot(view: &PlayerView, unit: &UnitView) -> bool {
    if !can_shoot(view, unit) {
        return false;
    }
    let in_sight = |h: Hex| {
        let d = unit.pos.distance(h);
        d >= 1 && d <= unit.range && view.tile(h).is_some_and(|t| t.visible)
    };
    let mut targets = view
        .units
        .iter()
        .filter(|u| u.military && at_war(view, u.owner))
        .map(|u| u.pos)
        .chain(
            view.cities
                .iter()
                .filter(|c| at_war(view, c.owner) && !crate::look::city_at_floor(view, c))
                .map(|c| c.pos),
        )
        .chain(
            view.barbarian_camps
                .iter()
                .filter(|c| c.visible && !view.units.iter().any(|u| u.pos == c.pos))
                .map(|c| c.pos),
        );
    targets.any(|h| in_sight(h) && shot_clear(view, unit, h))
}

/// TS `shotBlockReason(...) === null` for the viewer's own unit.
pub(crate) fn shot_clear(view: &PlayerView, unit: &UnitView, to: Hex) -> bool {
    let terrain = |h: Hex| view.tile(h).and_then(|t| t.terrain);
    let air = legatum_core::data::unit_class(unit.kind) == Some(UnitClass::Air);
    if !air && matches!(terrain(unit.pos), Some(Terrain::Coast | Terrain::Ocean)) {
        return false;
    }
    let walled = view
        .cities
        .iter()
        .any(|c| c.owner == view.me && c.pos == unit.pos && c.walls);
    let steel = view.research.known.contains(&TechId::Steel);
    walled
        || air
        || legatum_core::data::indirect_fire(unit.kind, steel)
        || legatum_core::los::blocker(unit.pos, to, terrain).is_none()
}
