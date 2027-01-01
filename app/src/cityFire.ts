// City fire on a move preview (#1577). Walled cities shoot in the ranged phase, before anyone
// moves (legatum-rules movement), so a unit ordered away from a walled enemy city still takes
// that city's shot where it stands. The move preview names that shot, and the walled enemy city
// a multi-turn route stops in range of for the night.
import { Game } from './wasm-pkg/legatum.js';
import type { CityView, DiplomaticAction, Hex, Order, PlayerView, UnitKind, UnitView } from './types';
import { cityCanFire } from './combat';
import { isThreat, queueDiplomacy, queuedWarTeams, withQueuedWars } from './diplomacy';
import { distance, hexEq } from './hex';
import { engineWork } from './frameTelemetry';
import { liveEngineFor } from './settlement';
import type { PathStep } from './path';
import { roman } from './brand/roman';
import { UNIT_STATS, itemName, unitClass } from './data';

const promotedViews = new WeakMap<PlayerView, { key: string; view: PlayerView }>();

/** Wars (including immediate defenders) and free promotions resolve before city fire.
 * An attack replaces an upgrade. Only upgradeSaves models taking that order instead. */
export function cityFireView(view: PlayerView, orders: readonly Order[], teams = queuedWarTeams(view, orders)): PlayerView {
  const war = withQueuedWars(view, teams);
  const promotions = orders.filter((o) => o.type === 'PromoteUnit');
  if (!promotions.length) return war;
  const key = promotions.map((o) => `${o.unit}:${o.perk}`).join(',');
  const cached = promotedViews.get(war);
  if (cached?.key === key) return cached.view;
  const units = war.units.map((u) => {
    if (u.owner !== war.me || !u.promotion_choices) return u;
    const choice = promotions.find((o) => o.unit === u.id && u.promotion_choices?.includes(o.perk));
    return choice ? { ...u, promotions: [...(u.promotions ?? []), choice.perk], promotion_choices: null } : u;
  });
  const projected = { ...war, units };
  promotedViews.set(war, { key, view: projected });
  return projected;
}

/** Only an immediate declaration can cause a shot this turn. Use the seat's last sight of each city. */
export function declarationFire(view: PlayerView, unit: UnitView, war: DiplomaticAction, orders: Order[]) {
  if (war.effective_turn !== view.turn) return null;
  const planned = cityFireView(view, queueDiplomacy(orders, war.order, view));
  const city = lethalCityName(planned, unit);
  if (!city) return null;
  const unseen = cityFireOnUnit(planned, unit).find((shot) => !shot.city.visible);
  return { city, caveat: unseen ? ` ${unseen.city.name} is out of sight, so this uses what you last saw.` : '' };
}

/** For a lethal forecast, compare with the same promotions and no new Wars. */
export function cityFireAdvice(view: PlayerView, unit: UnitView, orders: readonly Order[]): string {
  return !orders.some((o) => o.type === 'DeclareWar') || cityFireIsLethal(cityFireView(view, orders, []), unit)
    ? 'No order can save it.' : 'Cancel the War declaration to save it.';
}

/** One walled enemy city's shot at a unit this turn (core `forecast::city_strike_target` + `forecast_city_strike`). */
export interface CityShot { city: CityView; damage: number }

const shotCache = new WeakMap<PlayerView, Map<number, CityShot[]>>();

/** The walled enemy cities that fire at `unit` this turn before anyone moves, with the damage (capped at its health). */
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

/** True when the walled enemy cities' shots this turn destroy `unit` before it can move or act. */
export function cityFireIsLethal(view: PlayerView, unit: UnitView): boolean {
  const shots = cityFireOnUnit(view, unit);
  return shots.length > 0 && shots.reduce((sum, shot) => sum + shot.damage, 0) >= unit.hp;
}

const upgradeCache = new WeakMap<PlayerView, Map<string, boolean>>();

/**
 * True when city fire destroys `unit` this turn as it stands, but an upgrade to `liveTarget`
 * (or the turn-start legal target when `liveTarget` is omitted) makes it survive. Upgrades resolve
 * before the ranged phase and the shot uses the new kind's defense (core `unit_phases_before_cities`,
 * then `resolve_ranged`), plus Rome's Castrum heal for a melee unit upgraded in its own walled city.
 * The forecast reruns core `city_strike_target` + `forecast_city_strike` on a copy of the view with
 * the unit already upgraded, cached by `(unit.id, to)` so queue changes stay fresh.
 */
export function upgradeSaves(view: PlayerView, unit: UnitView, liveTarget?: UnitKind | null): boolean {
  if (!cityFireIsLethal(view, unit)) return false;
  let to: UnitKind | null | undefined;
  if (liveTarget !== undefined) {
    if (liveTarget === null) return false;
    to = liveTarget;
  } else {
    to = unit.upgrade_to ?? UNIT_STATS[unit.kind]?.upgradesTo;
    if (!to || unit.upgrade_cost == null || unit.upgrade_supply_blocker) return false;
  }
  let cache = upgradeCache.get(view);
  if (!cache) upgradeCache.set(view, cache = new Map());
  const key = `${unit.id}:${to}`;
  const hit = cache.get(key);
  if (hit !== undefined) return hit;
  const castrum = view.players.find((p) => p.id === unit.owner)?.faction === 'Rome' && unitClass(unit.kind) === 'Melee'
    && view.cities.some((c) => c.owner === unit.owner && hexEq(c.pos, unit.pos) && c.detail?.buildings.includes('Walls'));
  const hp = castrum ? Math.min(100, unit.hp + 50) : unit.hp;
  const after = { ...view, units: view.units.map((u) => u.id === unit.id ? { ...u, kind: to, hp } : u) };
  const raw = engineWork(() => JSON.parse(Game.city_fire_on_unit(JSON.stringify(after), unit.id))) as { damage: number }[];
  const saves = raw.reduce((sum, shot) => sum + shot.damage, 0) < hp;
  cache.set(key, saves);
  return saves;
}

/** The city whose shot this turn destroys `unit` before anyone moves (earlier shots counted), or null when none does. */
export function lethalCityName(view: PlayerView, unit: UnitView): string | null {
  let hp = unit.hp;
  for (const { city, damage } of cityFireOnUnit(view, unit)) {
    if (damage >= hp) return city.name;
    hp -= damage;
  }
  return null;
}

/**
 * The city-fire lines for this unit's shots before anyone moves, in the order they land. `skip` is a city
 * whose shot another card already counts (the attacked city on an attack card): its damage still
 * counts toward a lethal total but is not named again. Lethality always counts every shot.
 */
function shotLines(view: PlayerView, unit: UnitView, skip: Hex | null): { lines: string[]; lethal: boolean } {
  const lines: string[] = [];
  let hp = unit.hp;
  let skipped: string | null = null;
  for (const { city, damage } of cityFireOnUnit(view, unit)) {
    const named = !skip || !hexEq(city.pos, skip);
    if (damage >= hp) {
      // The attack card names a lethal shot from the attacked city itself; said here only when earlier shots made it lethal.
      if (named) lines.push(`${skipped ? `After ${skipped}'s shot, ` : ''}${city.name} destroys this unit before anyone moves (−${damage}\u00a0health).`);
      else if (lines.length) lines.push(`${city.name}'s shot then destroys it before anyone moves.`);
      return { lines, lethal: true };
    }
    if (named) lines.push(`${city.name} fires at this unit before anyone moves (−${damage}\u00a0health).`);
    else skipped = city.name;
    hp -= damage;
  }
  return { lines, lethal: false };
}

/**
 * The unit card's city-fire line: the shots this unit takes this turn whatever it is ordered to do
 * ("before anyone moves": staying put does not dodge them). Null when none.
 */
export function unitCityFireText(view: PlayerView, unit: UnitView): string | null {
  if (!unit.military || unit.owner !== view.me) return null;
  const { lines } = shotLines(view, unit, null);
  return lines.length ? lines.join(' ') : null;
}

/**
 * The move preview's city-fire lines: the shot this unit takes before anyone moves, and the walled
 * enemy cities the route ends a turn in range of on its way (the destination is the player's own
 * pick and is left out). `target` is the tile the route ends on: when it is a walled city that shoots
 * this unit, that city's attack card already counts its shot, so that one shot is not named twice
 * (it still counts toward a lethal total). Every other shot is named, also on a move onto a civilian
 * or a field unit. Turns are named with the map's route numerals (I, II). Null when nothing applies.
 */
export function routeCityFireText(view: PlayerView, unit: UnitView, steps: readonly PathStep[] | null, target: Hex | null = null): string | null {
  if (!unit.military || unit.owner !== view.me) return null;
  const { lines, lethal } = shotLines(view, unit, target);
  if (lethal) return lines.length ? lines.join(' ') : null;
  const last = steps?.at(-1);
  const stops = new Map<number, { city: CityView; turns: number[] }>();
  for (const s of steps ?? []) {
    if (!s.endsTurn || !last || hexEq(s.hex, last.hex)) continue;
    for (const city of (view.cities ?? []).filter((c) => firesAt(view, c, s.hex))) {
      const entry = stops.get(city.id) ?? { city, turns: [] };
      entry.turns.push(s.turn);
      stops.set(city.id, entry);
    }
  }
  for (const { city, turns } of stops.values()) {
    const when = turns.length === 1 && turns[0] === 1 ? 'this turn' : `turn${turns.length > 1 ? 's' : ''} ${listTurns(turns.map(roman))}`;
    const walls = itemName({ kind: 'Building', building: 'Walls' }, view.players.find((p) => p.id === city.owner)?.faction);
    lines.push(`Ends ${when} within range of ${city.name}'s ${walls}.`);
  }
  return lines.length ? lines.join(' ') : null;
}

const listTurns = (t: string[]) => (t.length === 1 ? t[0] : `${t.slice(0, -1).join(', ')} and ${t[t.length - 1]}`);
