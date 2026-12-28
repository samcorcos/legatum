// What razing a captured city destroys, from the core's raze rule (`rules/cities.rs::apply_order`, Order::Raze): the city and every
// building in it, the improvements and landmarks on its tiles (a world wonder or a goal building goes with its held VP), and the
// aircraft based there. The confirm lists exactly these, so a wonder never burns unannounced.
import { goalVpIn, missionsOn } from './missions/model';
import type { GameClient } from './client';
import { BUILDING_NAME, GREAT_WORK_VP, RULES, isGreatWork, itemName, sameItem, theName } from './data';
import { engineWork } from './frameTelemetry';
import { tileIndex } from './hex';
import { effectiveProduction } from './orders';
import { counted } from './plural';
import { GOAL_CITY_FACTION, GOAL_CITY_TITLE, goalCitiesAt } from './goalCities';
import { cityAfterTombOrder } from './tombForecast';
import type { BuildingKind, CityView, Faction, Order, PlayerView, ProductionOption } from './types';

export interface RazeLosses {
  /** World wonders in the city's tiles, with the held VP each costs its builder. */
  works: { name: string; vp: number }[];
  /** Capturable goal buildings (the Yam Relay Station, the Imperial Diwan) and goal cities (the Colonia Victrix, the Royal Tomb), with the goal VP each carries. */
  goals: { name: string; vp: number }[];
  buildings: string[];
  /** Improved tiles among every tile the city owns. */
  improved: number;
  /** Null while unknown: the confirm then says any aircraft still there would be lost. */
  aircraft: number | null;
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
 * Projected population entering this turn's raze tick, accounting for both queued
 * population-consuming purchases (such as a Settler) and ordinary population-consuming
 * production completing this turn. `tombStopped`: the Royal Tomb takes this turn's Production, so only a build
 * already paid for completes.
 */
export function projectedPopulationForRaze(
  city: Pick<CityView, 'id' | 'population' | 'occupation_lock' | 'detail'>,
  orders: readonly Order[] = [],
  tombStopped = false,
  view?: PlayerView,
): number {
  let pop = city.population;
  let extraSettlers = 0;
  for (const o of orders) {
    if (o.type !== 'BuyItem') continue;
    if (o.item.kind === 'Unit' && o.item.unit === 'Settler') extraSettlers += 1;
    if (o.city !== city.id) continue;
    const opt = city.detail?.options.find((x) => sameItem(x.item, o.item));
    const consumesPop = opt ? !!opt.consumes_population : (o.item.kind === 'Unit' && o.item.unit === 'Settler');
    if (consumesPop && pop >= 2) pop -= 1;
  }
  const effectiveCity = view && 'owner' in city ? cityAfterTombOrder(view, city as CityView, orders) : city;
  const production = (o: ProductionOption) => tombStopped ? 0 : o.yields.total.production;
  const nextTurn = (o: ProductionOption) => tombStopped ? o.production_stored >= o.cost : o.turns === 1;
  const d = effectiveCity.detail;
  if (d && d.resistance === 0 && effectiveCity.occupation_lock == null && pop >= 2) {
    const producing = effectiveProduction([...orders], effectiveCity.id, d.producing);
    if (producing) {
      const opt = d.options.find((x) => sameItem(x.item, producing));
      if (opt?.consumes_population) {
        const isSettler = producing.kind === 'Unit' && producing.unit === 'Settler';
        if (isSettler && view) {
          // Account for earlier own cities (lower id) completing a Settler this turn, escalating cost.
          const ownCities = view.cities.filter((c) => c.owner === view.me).sort((a, b) => a.id - b.id);
          const liveSettlers = view.units.filter((u) => u.owner === view.me && u.kind === 'Settler').length;
          const faction = view.players.find((p) => p.id === view.me)?.faction;
          const hasMilitaryScience = view.research.known.includes('MilitaryScience');
          const settlerCost = (extra: number) => {
            const scale = Math.max(0, ownCities.length + liveSettlers + extra - 1);
            const base = RULES.unitStats.Settler.cost + RULES.settlerCostStep * scale;
            const full = faction === 'Sparta' ? Math.floor((base * 3 + 1) / 2) : base;
            const discounted = hasMilitaryScience ? Math.floor((full * 90) / 100) : full;
            return scale === 0 ? Math.floor((discounted * RULES.firstSettlerPercent) / 100) : discounted;
          };
          for (const other of ownCities) {
            if (other.id >= effectiveCity.id) break;
            const otherEff = cityAfterTombOrder(view, other, orders);
            if (!otherEff.detail || otherEff.detail.resistance > 0 || otherEff.occupation_lock != null || otherEff.population < 2) continue;
            const otherProd = effectiveProduction([...orders], otherEff.id, otherEff.detail.producing);
            if (otherProd?.kind !== 'Unit' || otherProd.unit !== 'Settler') continue;
            const otherOpt = otherEff.detail.options.find((x) => sameItem(x.item, otherProd));
            if (!otherOpt) continue;
            const otherCompletes = extraSettlers > 0
              ? otherOpt.production_stored + production(otherOpt) >= settlerCost(extraSettlers) && otherOpt.turns > 0
              : nextTurn(otherOpt);
            if (otherCompletes) extraSettlers += 1;
          }
          const completes = extraSettlers > 0
            ? opt.production_stored + production(opt) >= settlerCost(extraSettlers) && opt.turns > 0
            : nextTurn(opt);
          if (completes) pop -= 1;
        } else if (nextTurn(opt)) {
          pop -= 1;
        }
      }
    }
  }
  return pop;
}

/**
 * Whether `city` is projected to be destroyed by razing at the end of this turn, respecting
 * queued Raze start/stop orders, population-consuming purchases, and completing Settler production.
 */
export function isRazingFinalTurn(
  city: Pick<CityView, 'id' | 'population' | 'razing' | 'occupation_lock' | 'detail'>,
  orders: readonly Order[] = [],
  tombStopped = false,
  view?: PlayerView,
): boolean {
  if (!effectiveRazing(city, orders)) return false;
  return projectedPopulationForRaze(city, orders, tombStopped, view) <= 1;
}

/** How many aircraft razing the city this turn would destroy, from the engine. Null: not known yet, or no engine to ask. */
function lostAircraft(view: PlayerView, cityId: number, orders: readonly Order[], client: Pick<GameClient, 'razeLostAircraft'> | null | undefined): number | null {
  const hasPlaneHere = (view.aircraft ?? []).some((a) => a.city === cityId)
    || orders.some((o) => o.type === 'Rebase' && o.to === cityId);
  if (!hasPlaneHere) return 0;
  return engineWork(() => client?.razeLostAircraft?.(view.me, cityId, orders))?.length ?? null;
}

export function razeLosses(view: PlayerView, city: CityView, orders: readonly Order[] = [], client?: Pick<GameClient, 'razeLostAircraft'> | null): RazeLosses {
  const owner = view.players.find((p) => p.id === city.owner)?.faction;
  const landmarks = view.tiles.flatMap((t) => (t.landmark && t.landmark.city === city.id ? [t.landmark] : []));
  const detail = city.detail;
  return {
    works: landmarks.filter((l) => isGreatWork(l.building)).map((l) => ({ name: BUILDING_NAME[l.building], vp: l.of === city.owner && !missionsOn(view) ? GREAT_WORK_VP : 0 })),
    goals: [...landmarks.filter((l) => !isGreatWork(l.building)).map((l) => ({ name: BUILDING_NAME[l.building], vp: GOAL_BUILDING_FACTION[l.building] ? goalVpIn(view, GOAL_BUILDING_FACTION[l.building]!) : 0 })),
      // Rome's Colonia and Egypt's tomb are the city itself: razing it ends the goal and its held VP.
      ...goalCitiesAt(view, city.id).map((g) => ({ name: GOAL_CITY_TITLE[g.kind], vp: goalVpIn(view, GOAL_CITY_FACTION[g.kind]) }))],
    buildings: (detail?.buildings ?? []).map((b) => itemName({ kind: 'Building', building: b }, owner)),
    improved: (detail?.territory ?? []).filter((h) => view.tiles[tileIndex(h, view.width, view.height)]?.improvement).length,
    aircraft: lostAircraft(view, city.id, orders, client),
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
    ...(l.aircraft === null ? ['any aircraft still based there'] : l.aircraft ? [`${counted(l.aircraft, 'aircraft', 'aircraft')} based there`] : []),
  ];
}
