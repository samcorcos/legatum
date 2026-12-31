// What a ranged unit could shoot at this turn, from the player's own knowledge (core
// `battle::ranged_target` / `ranged_camp`). Kept free of the store so orders.ts and the unit card can
// ask it without an import cycle; commands.ts re-exports the target tests.
import type { Hex, PlayerView, UnitView } from './types';
import { cityAtFloor } from './bombard';
import { atWar, canEnter } from './diplomacy';
import { distance, hexEq, tileIndex } from './hex';
import { shotBlockReason } from './los';
import { isWaterTerrain, attacksInMelee } from './data';

function enemyMilitaryAt(v: PlayerView, h: Hex): boolean {
  return v.units.some((u) => hexEq(u.pos, h) && u.military && atWar(v, u.owner));
}

/** A target a ranged attack can hit now: a military unit or city of a team at War (or barbarians), or an empty barbarian camp in sight (rules 141: a shot destroys it). */
export function rangedEnemyAt(v: PlayerView, h: Hex): boolean {
  return v.cities.some((c) => hexEq(c.pos, h) && atWar(v, c.owner))
    || enemyMilitaryAt(v, h)
    || emptyCampAt(v, h);
}

/** A barbarian camp in sight with no unit on it: a shot or air strike destroys it (core `rules::bombard`, no Gold). */
export function emptyCampAt(v: PlayerView, h: Hex): boolean {
  return (v.barbarian_camps ?? []).some((c) => c.visible && hexEq(c.pos, h))
    && !v.units.some((u) => hexEq(u.pos, h));
}

function canShoot(view: PlayerView, unit: UnitView): boolean {
  if (unit.owner !== view.me || unit.ranged <= 0 || unit.moves_left <= 0 || unit.occupation_lock != null) return false;
  const tile = view.tiles[tileIndex(unit.pos, view.width, view.height)];
  return !!tile && !isWaterTerrain(tile.terrain) && canEnter(view, unit.kind, tile.owner ?? null);
}

/**
 * True when this unit of yours can make a ranged attack this turn at something in sight: it has moves,
 * is free to shoot (not holding a city down, not embarked, not in closed foreign territory), and a target
 * at War is within range with a clear line. Ranged attacks land together with walled-city fire (core
 * `battle::resolve_ranged`), so a unit that city fire destroys this turn still gets this shot off.
 * An empty city whose last population no shot can kill is no target. `camps` false leaves out empty barbarian camps, which are better walked into.
 */
export function hasRangedShot(view: PlayerView, unit: UnitView, camps = true): boolean {
  if (!canShoot(view, unit)) return false;
  const targets = [
    ...view.units.filter((u) => u.military && atWar(view, u.owner)).map((u) => u.pos),
    ...view.cities.filter((c) => atWar(view, c.owner) && !cityAtFloor(view, c)).map((c) => c.pos),
    ...(camps ? view.barbarian_camps ?? [] : []).filter((c) => emptyCampAt(view, c.pos)).map((c) => c.pos),
  ];
  return targets.some((h) => clearShot(view, unit, h));
}

/** The tile is in range, in sight (core `battle::check_visible`) and has a clear line, whatever stands on it. */
function clearShot(view: PlayerView, unit: UnitView, h: Hex): boolean {
  const d = distance(unit.pos, h);
  return d >= 1 && d <= unit.range && !!view.tiles[tileIndex(h, view.width, view.height)]?.visible
    && !shotBlockReason(view, unit.pos, h, unit.kind);
}

/**
 * A tap or right-click on this tile shoots instead of charging (Civ 6): the unit is one of yours that fights only at range
 * (an Archer, not a Keshig, which can do both), and a target at War there is in range with a clear line. Out of range, or
 * with nothing to shoot, the order stays a move. So does an empty barbarian camp: walking in earns its Gold and a shot
 * earns nothing, so only the Ranged Attack order shoots it (maintainer, 2026-12-27).
 */
export function shootsOnTap(view: PlayerView, unit: UnitView, h: Hex, mode: 'normal' | 'move' | 'ranged' = 'normal'): boolean {
  if (mode === 'ranged') return true; // Explicit targeting reports invalid shots instead of moving.
  if (unit.owner !== view.me || unit.ranged <= 0 || attacksInMelee(unit.kind)) return false;
  // Move protects against accidental charges in the field. Shooting a zero-health city kills its population, so Move still enters one.
  const target = mode === 'move'
    ? canShoot(view, unit) && enemyMilitaryAt(view, h) && !view.cities.some((c) => hexEq(c.pos, h))
    : rangedEnemyAt(view, h) && !emptyCampAt(view, h);
  return target && clearShot(view, unit, h);
}
