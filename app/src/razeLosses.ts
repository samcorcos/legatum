// What razing a captured city destroys, from the core's raze rule (`rules/cities.rs::apply_order`, Order::Raze): the city and every
// building in it, the improvements and landmarks on its tiles (a world wonder or a great deed's building goes with it), and the
// aircraft based there. The confirm lists exactly these, so a wonder never burns unannounced.
import type { GameClient } from './client';
import { BUILDING_NAME, RULES, isGreatWork, isNoGoldPlayer, itemName, sameItem, theName } from './data';
import { engineWork } from './frameTelemetry';
import { tileIndex } from './hex';
import { isOccupied } from './limitedWars';
import { effectiveProduction } from './orders';
import { counted } from './plural';
import { GOAL_CITY_TITLE, goalCitiesAt } from './goalCities';
import { cityAfterOrders } from './tombForecast';
import type { CityView, Order, PlayerView, ProductionOption } from './types';

export interface RazeLosses {
  /** World wonders on the city's tiles, then the buildings and cities of a great deed (the Yam Relay Station, the Imperial Diwan, the Colonia Victrix, the Royal Tomb). */
  works: string[];
  buildings: string[];
  /** Improved tiles among every tile the city owns. */
  improved: number;
  /** Null while unknown: the confirm then says any aircraft still there would be lost. */
  aircraft: number | null;
}

/** Whether `city` will actively raze this turn after applying queued `Raze` toggle orders. */
export function effectiveRazing(city: Pick<CityView, 'id' | 'razing'>, orders: readonly Order[] = []): boolean {
  let active = !!city.razing;
  for (const o of orders) {
    if (o.type === 'Raze' && o.city === city.id) active = o.razing ?? true;
  }
  return active;
}

/** What each lost population pays you: Gold, or for the Inca Food in another city of theirs, null with none to take it (core `food_target`). */
export function razeReward(view: PlayerView, city: Pick<CityView, 'id'>, orders: readonly Order[]): 'Gold' | 'Food' | null {
  if (!isNoGoldPlayer(view)) return 'Gold';
  return view.cities.some((c) => c.id !== city.id && c.owner === view.me && !isOccupied(c) && !effectiveRazing(c, orders)) ? 'Food' : null;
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
  /** The population a build or purchase takes: 1 for each unit it gives. */
  const takes = (o: ProductionOption) => o.consumes_population ? o.units ?? 1 : 0;
  let pop = city.population;
  let extraSettlers = 0;
  for (const o of orders) {
    if (o.type !== 'BuyItem') continue;
    if (o.item.kind === 'Unit' && o.item.unit === 'Settler') extraSettlers += 1;
    if (o.city !== city.id) continue;
    const opt = city.detail?.options.find((x) => sameItem(x.item, o.item));
    const taken = opt ? takes(opt) : Number(o.item.kind === 'Unit' && o.item.unit === 'Settler');
    if (pop > taken) pop -= taken;
  }
  const effectiveCity = view && 'owner' in city ? cityAfterOrders(view, city as CityView, orders) : city;
  const production = (o: ProductionOption) => tombStopped ? 0 : o.yields.total.production;
  const nextTurn = (o: ProductionOption) => tombStopped ? o.production_stored >= o.cost : o.turns === 1;
  const d = effectiveCity.detail;
  if (d && d.resistance === 0 && effectiveCity.occupation_lock == null && pop >= 2) {
    const producing = effectiveProduction([...orders], effectiveCity.id, d.producing);
    if (producing) {
      const opt = d.options.find((x) => sameItem(x.item, producing));
      if (opt && takes(opt) && pop > takes(opt)) {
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
            const otherEff = cityAfterOrders(view, other, orders);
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
          pop -= takes(opt);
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
    works: [...landmarks.filter((l) => isGreatWork(l.building)), ...landmarks.filter((l) => !isGreatWork(l.building))].map((l) => BUILDING_NAME[l.building])
      // Rome's Colonia and Egypt's tomb are the city itself: razing it ends them.
      .concat(goalCitiesAt(view, city.id).map((g) => GOAL_CITY_TITLE[g.kind])),
    buildings: (detail?.buildings ?? []).map((b) => itemName({ kind: 'Building', building: b }, owner)),
    improved: (detail?.territory ?? []).filter((h) => view.tiles[tileIndex(h, view.width, view.height)]?.improvement).length,
    aircraft: lostAircraft(view, city.id, orders, client),
  };
}

/** One line per kind of loss, wonders first. Empty kinds are left out. */
export function razeLossLines(l: RazeLosses): string[] {
  return [
    ...l.works.map(theName),
    ...(l.buildings.length ? [`${counted(l.buildings.length, 'building')}: ${l.buildings.join(', ')}`] : []),
    ...(l.improved ? [`${counted(l.improved, 'improvement')} on its tiles`] : []),
    ...(l.aircraft === null ? ['any aircraft still based there'] : l.aircraft ? [`${counted(l.aircraft, 'aircraft', 'aircraft')} based there`] : []),
  ];
}
