// City fire on a move preview (#1577). Walled cities shoot in the ranged phase, before anyone
// moves (legatum-rules movement), so a unit ordered away from a walled enemy city still takes
// that city's shot where it stands. The move preview names that shot, and the walled enemy city
// a multi-turn route stops in range of for the night.
import { Game } from './wasm-pkg/legatum.js';
import type { CityView, Hex, PlayerView, UnitView } from './types';
import { cityCanFire } from './combat';
import { isThreat } from './diplomacy';
import { distance, hexEq } from './hex';
import { engineWork } from './frameTelemetry';
import { liveEngineFor } from './settlement';
import type { PathStep } from './path';

/** One walled enemy city's shot at a unit this turn (core `forecast::city_strike_target` + `forecast_city_strike`). */
export interface CityShot { city: CityView; damage: number }

const shotCache = new WeakMap<PlayerView, Map<number, CityShot[]>>();

/** The walled enemy cities that shoot `unit` this turn before it moves, with the damage (capped at its health). */
export function cityFireOnUnit(view: PlayerView, unit: UnitView): CityShot[] {
  if (!unit.military || unit.owner !== view.me || !(view.cities ?? []).some((c) => firesAt(view, c, unit.pos))) return [];
  let cache = shotCache.get(view);
  if (!cache) shotCache.set(view, cache = new Map());
  const hit = cache.get(unit.id);
  if (hit) return hit;
  const live = liveEngineFor(view);
  const raw = engineWork(() => JSON.parse(
    live?.engine.player_city_fire_on_unit
      ? live.engine.player_city_fire_on_unit(live.player, unit.id)
      : Game.city_fire_on_unit(JSON.stringify(view), unit.id),
  )) as { city: number; damage: number }[];
  const shots = raw.flatMap(({ city, damage }) => {
    const c = view.cities.find((x) => x.id === city);
    return c ? [{ city: c, damage }] : [];
  });
  cache.set(unit.id, shots);
  return shots;
}

/** A walled enemy city with health left fires at hostile military units 1 to 2 tiles away. */
function firesAt(view: PlayerView, city: CityView, at: Hex): boolean {
  const d = distance(city.pos, at);
  return d >= 1 && d <= 2 && isThreat(view, city.owner) && cityCanFire(city.walls, city.hp);
}

/**
 * The move preview's city-fire lines: the shot this unit takes before it moves, and the walled
 * enemy city its route stops in range of tonight (only for a route longer than one turn). Null
 * when neither applies.
 */
export function routeCityFireText(view: PlayerView, unit: UnitView, steps: readonly PathStep[] | null): string | null {
  if (!unit.military || unit.owner !== view.me) return null;
  const lines: string[] = [];
  let hp = unit.hp;
  for (const { city, damage } of cityFireOnUnit(view, unit)) {
    const deadly = damage >= hp;
    lines.push(`${city.name} fires before this unit moves: −${damage} health${deadly ? ', which destroys it' : ''}.`);
    hp -= damage;
    if (deadly) return lines.join(' ');
  }
  const night = steps?.find((s) => s.endsTurn && s.turn === 1);
  const last = steps?.at(-1);
  if (night && last && !hexEq(night.hex, last.hex)) {
    const city = (view.cities ?? []).find((c) => firesAt(view, c, night.hex));
    if (city) lines.push(`Stops in range of ${city.name}'s Walls tonight.`);
  }
  return lines.length ? lines.join(' ') : null;
}
