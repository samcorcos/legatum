// What razing a captured city destroys, from the core's raze rule (`rules/cities.rs::apply_order`, Order::Raze): the city and every
// building in it, the improvements and landmarks on its tiles (a world wonder or a goal building goes with its held VP), and the
// aircraft based there. The confirm lists exactly these, so a wonder never burns unannounced.
import { Game } from './wasm-pkg/legatum.js';
import { BUILDING_NAME, GREAT_WORK_VP, factionGoalVp, isGreatWork, itemName, theName } from './data';
import { engineWork } from './frameTelemetry';
import { tileIndex } from './hex';
import { counted } from './plural';
import { GOAL_CITY_FACTION, GOAL_CITY_TITLE, goalCitiesAt } from './goalCities';
import { liveEngineFor } from './settlement';
import type { BuildingKind, CityView, Faction, Order, PlayerView } from './types';

export interface RazeLosses {
  /** World wonders in the city's tiles, with the held VP each costs its builder. */
  works: { name: string; vp: number }[];
  /** Capturable goal buildings (the Yam Relay Station, the Imperial Diwan) and goal cities (the Colonia Victrix, the Royal Tomb), with the goal VP each carries. */
  goals: { name: string; vp: number }[];
  buildings: string[];
  /** Improved tiles among every tile the city owns. */
  improved: number;
  aircraft: number;
}

/** The faction whose goal a capturable goal building scores. */
const GOAL_BUILDING_FACTION: Partial<Record<BuildingKind, Faction>> = { YamRelayStation: 'Mongols', ImperialDiwan: 'India' };

/** Whether `city` will actively raze this turn after applying queued `Raze` toggle orders. */
export function effectiveRazing(city: Pick<CityView, 'id' | 'razing'>, orders: readonly Order[] = []): boolean {
  let active = !!city.razing;
  for (const o of orders) {
    if (o.type === 'Raze' && o.city === city.id) active = o.razing ?? true;
  }
  return active;
}

/**
 * Whether `city` is projected to be destroyed by razing at the end of this turn, respecting
 * queued Raze start/stop orders and population-consuming purchases (such as a Settler).
 */
export function isRazingFinalTurn(
  city: Pick<CityView, 'id' | 'population' | 'razing' | 'detail'>,
  orders: readonly Order[] = [],
): boolean {
  if (!effectiveRazing(city, orders)) return false;
  let pop = city.population;
  for (const o of orders) {
    if (o.type !== 'BuyItem' || o.city !== city.id) continue;
    const opt = city.detail?.options.find((x) =>
      x.item.kind === o.item.kind
      && (x.item.kind === 'Unit' && o.item.kind === 'Unit' ? x.item.unit === o.item.unit
        : x.item.kind === 'Building' && o.item.kind === 'Building' ? x.item.building === o.item.building
        : x.item.kind === 'Project' && o.item.kind === 'Project' ? x.item.project === o.item.project
        : false));
    const consumesPop = opt ? !!opt.consumes_population : (o.item.kind === 'Unit' && o.item.unit === 'Settler');
    if (consumesPop) pop = Math.max(0, pop - 1);
  }
  return pop <= 1;
}

/** Engine-projected aircraft IDs lost if `cityId` is razed alongside `orders` (one engine: never duplicate hangar rules in TS). */
export function projectedRazeLostAircraft(view: PlayerView, cityId: number, orders: readonly Order[] = []): number[] {
  if (!(view.aircraft ?? []).some((a) => a.city === cityId)) return [];
  const ordersJson = JSON.stringify(orders);
  const live = liveEngineFor(view);
  return engineWork(() => JSON.parse(
    live?.engine.player_raze_lost_aircraft
      ? live.engine.player_raze_lost_aircraft(live.player, cityId, ordersJson)
      : Game.raze_lost_aircraft(JSON.stringify(view), cityId, ordersJson),
  ) as number[]);
}

export function razeLosses(view: PlayerView, city: CityView, orders: readonly Order[] = []): RazeLosses {
  const owner = view.players.find((p) => p.id === city.owner)?.faction;
  const landmarks = view.tiles.flatMap((t) => (t.landmark && t.landmark.city === city.id ? [t.landmark] : []));
  const detail = city.detail;
  return {
    works: landmarks.filter((l) => isGreatWork(l.building)).map((l) => ({ name: BUILDING_NAME[l.building], vp: l.of === city.owner ? GREAT_WORK_VP : 0 })),
    goals: [...landmarks.filter((l) => !isGreatWork(l.building)).map((l) => ({ name: BUILDING_NAME[l.building], vp: GOAL_BUILDING_FACTION[l.building] ? factionGoalVp(GOAL_BUILDING_FACTION[l.building]!) : 0 })),
      // Rome's Colonia and Egypt's tomb are the city itself: razing it ends the goal and its held VP.
      ...goalCitiesAt(view, city.id).map((g) => ({ name: GOAL_CITY_TITLE[g.kind], vp: factionGoalVp(GOAL_CITY_FACTION[g.kind]) }))],
    buildings: (detail?.buildings ?? []).map((b) => itemName({ kind: 'Building', building: b }, owner)),
    improved: (detail?.territory ?? []).filter((h) => view.tiles[tileIndex(h, view.width, view.height)]?.improvement).length,
    aircraft: projectedRazeLostAircraft(view, city.id, orders).length,
  };
}

/** "the Marib Dam (−1 VP)": a wonder or goal building and the points it carries. */
export const razeWorkText = (w: { name: string; vp: number }): string => `${theName(w.name)}${w.vp ? ` (−${w.vp} VP)` : ''}`;

/** One line per kind of loss, wonders first. Empty kinds are left out. */
export function razeLossLines(l: RazeLosses): string[] {
  return [
    ...l.works.map(razeWorkText),
    ...l.goals.map(razeWorkText),
    ...(l.buildings.length ? [`${counted(l.buildings.length, 'building')}: ${l.buildings.join(', ')}`] : []),
    ...(l.improved ? [`${counted(l.improved, 'improvement')} on its tiles`] : []),
    ...(l.aircraft ? [`${counted(l.aircraft, 'aircraft', 'aircraft')} based there`] : []),
  ];
}
