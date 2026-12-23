// A city as the engine will forecast it once this turn's Royal Tomb order applies. The view knows only the work as it
// stands, so a Build or Pause ordered now would leave every yield, build time and growth number a turn behind.
// tombForecast.test.ts holds each number to the engine's own, with the work switched on and off.
import { sameItem } from './data';
import { tombOnAfterOrders, tombWorking } from './goalCities';
import type { CityView, CityYields, Order, PlayerView } from './types';

const LABEL = 'The Royal Tomb: this city works on it';
const turnsFor = (amount: number, perTurn: number): number | null => (amount <= 0 ? 1 : perTurn <= 0 ? null : Math.ceil(amount / perTurn));

/** The work takes the Production and the Food beyond what the city eats (core `economy::city_yields`); a pause gives both back. */
function withWork(y: CityYields, eaten: number, on: boolean): CityYields {
  const standing = y.sources.find((s) => s.label === LABEL)?.yields;
  if (!!standing === on) return y;
  const taken = standing ?? { food: Math.min(0, eaten - y.total.food), production: Math.min(0, 0 - y.total.production), gold: 0, science: 0 };
  if (!taken.food && !taken.production) return y;
  const sign = on ? 1 : -1;
  return {
    ...y,
    total: { ...y.total, food: y.total.food + sign * taken.food, production: y.total.production + sign * taken.production },
    sources: on ? [...y.sources, { label: LABEL, yields: taken }] : y.sources.filter((s) => s.label !== LABEL),
  };
}

/** One yields forecast of a city (a building's "after completion") with this turn's tomb order applied. */
export function yieldsAfterTombOrder(view: PlayerView, city: CityView, orders: readonly Order[], y: CityYields): CityYields {
  return city.owner === view.me ? withWork(y, 2 * city.population, tombOnAfterOrders(view, orders)) : y;
}

export function cityAfterTombOrder(view: PlayerView, city: CityView, orders: readonly Order[]): CityView {
  const d = city.detail, on = tombOnAfterOrders(view, orders);
  if (!d || city.owner !== view.me || on === tombWorking(view)) return city;
  const eaten = 2 * city.population;
  const yields = withWork(d.yields, eaten, on);
  const surplus = yields.total.food - eaten;
  // A unit the city can't make now waits; a building already under way goes on.
  const waits = d.producing?.kind === 'Unit' && !!d.unavailable?.some((u) => sameItem(u.item, d.producing));
  const blocked = !!d.production_stall || d.resistance > 0 || waits || d.options.some((o) => sameItem(o.item, d.producing) && !!o.resource_blocker);
  const options = d.options.map((o) => {
    const after = withWork(o.yields, eaten, on);
    return { ...o, yields: after, turns: o.item.kind === 'Project' || d.resistance > 0 ? o.turns : turnsFor(o.cost - o.production_stored, after.total.production) ?? -1 };
  });
  return {
    ...city,
    detail: {
      ...d, yields,
      idle_yields: d.idle_yields && withWork(d.idle_yields, eaten, on),
      options,
      // What any building gets a turn: Egypt works the same tiles whatever it builds.
      building_rate: on ? 0 : options.find((o) => o.item.kind === 'Building')?.yields.total.production ?? d.building_rate,
      turns_to_complete: blocked || d.production_cost == null ? null : turnsFor(d.production_cost - d.production_stored, yields.total.production),
      turns_to_grow: d.resistance > 0 || city.razing ? null : d.food_stored + surplus >= d.growth_threshold ? 1 : turnsFor(d.growth_threshold - d.food_stored, surplus),
    },
  };
}
