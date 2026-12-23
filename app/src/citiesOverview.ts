// The Cities overview (user, 2026-10-17: "which cities have the highest population... which has the highest
// production"): one row per city of yours, every number read from the view, the same fields the city's own panel
// shows. Nothing here forecasts: it picks, words and sorts.
import { growthProgress, nileBuildFood, projectRate, withoutTomb, type GrowthProgress } from './cityProgress';
import { itemName, sameItem } from './data';
import { improvementShortTitle } from './improvements';
import { tileIndex } from './hex';
import { cityStrengthRule } from './format';
import { effectiveProduction, isProductionOrder, productionQueue } from './orders';
import { cityAutomationFocus } from './automation';
import { foodTakenBy, tombOnAfterOrders, tombWorking } from './goalCities';
import { razeStep } from './razeOrders';
import type { CityBuildFocus, CityView, Faction, Order, PlayerView, ProductionItem, Yields } from './types';

export type CitySortKey = 'name' | 'population' | 'food' | 'production' | 'gold' | 'science' | 'defence' | 'build';
type SortDir = 'asc' | 'desc';
export interface CitySort { key: CitySortKey; dir: SortDir }

/** Production is the question the sheet was asked for, so it opens sorted by it. */
export const DEFAULT_CITY_SORT: CitySort = { key: 'production', dir: 'desc' };

/** The direction a column starts in when first clicked: names and "next to finish" run up, the numbers down. */
const firstDirection = (key: CitySortKey): SortDir => (key === 'name' || key === 'build' ? 'asc' : 'desc');

interface CityBuild {
  item: ProductionItem;
  name: string;
  stored: number;
  cost: number;
  /** Turns left; null while waiting, stalled or with no Production. */
  turns: number | null;
  state: 'building' | 'waiting';
  /** Chosen this turn, not yet played. */
  pending: boolean;
  /** A never-ending project's per-turn result ("+6 Gold/turn"), the city panel's own text; it has no cost, turns or stall. */
  rate?: string;
  /** Grow with an item queued after it: the core grows the city once, then starts this item. */
  then?: string;
}

export interface CityRow {
  id: number;
  name: string;
  isCapital: boolean;
  population: number;
  growth: GrowthProgress | null;
  /** Short growth text: "3 turns", "Short of Food". */
  growthText: string;
  growthBad: boolean;
  food: number;
  /** Food after the citizens eat (2 per population): what the growth text follows from. */
  foodNet: number;
  production: number;
  gold: number;
  science: number;
  strength: number;
  hp: number;
  maxHp: number;
  /** The wall tier the city has, named for the faction ("Walls", "Alpine Redoubt"), or null. */
  fort: string | null;
  /** How the strength is made up (the city panel's own tooltip). */
  strengthRule: string;
  build: CityBuild | null;
  focus?: CityBuildFocus | null;
  /** Nothing chosen: the same test as the "Choose production" decision. */
  idle: boolean;
}

const plural = (n: number) => `${n} turn${n === 1 ? '' : 's'}`;

function growthText(g: GrowthProgress | null, tribute: boolean, taken: string | undefined): string {
  if (!g) return '—';
  if (tribute && g.state !== 'starving' && g.state !== 'resisting' && g.state !== 'shortage') return 'Tribute';
  switch (g.state) {
    case 'growing': return g.turns === null ? '—' : plural(g.turns);
    case 'starving': return g.turns === null ? 'Starving' : `Starving: −1 in ${plural(g.turns)}`;
    case 'resisting': return 'Paused';
    case 'shortage': return 'Short of Food';
    default: return taken ?? 'Not growing';
  }
}

function fortName(city: CityView, faction: Faction | undefined): string | null {
  const level = city.walls_level ?? Number(city.walls);
  return level ? `${itemName({ kind: 'Building', building: 'Walls' }, faction)}${level > 1 ? ` ${['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'][level]}` : ''}` : null;
}

/** A city's growth once this turn's orders apply (its build, a Raze, the Royal Tomb's Build or Pause), and what takes
 *  its surplus Food while it isn't growing. A build chosen this turn changes the worked tiles, so its preview yields
 *  stand in. */
export function plannedGrowth(view: PlayerView, city: CityView, orders: readonly Order[]) {
  const d = city.detail!;
  const list = [...orders];
  const producing = effectiveProduction(list, city.id, d.producing);
  const pending = list.some((o) => isProductionOrder(o, city.id));
  const changed = pending && !(sameItem(producing, d.producing) || (!producing && !d.producing));
  const option = producing ? d.options.find((o) => sameItem(o.item, producing)) : undefined;
  const raze = razeStep(city, orders), razing = raze === 'starting' || raze === 'on';
  const tombNow = tombWorking(view), tomb = tombOnAfterOrders(view, orders), resumed = tombNow && !tomb;
  const forecast = changed ? (producing ? option?.yields ?? d.yields : d.idle_yields ?? d.yields) : d.yields;
  // The view's forecasts know the tomb work as it stands: a Pause ordered now gives back what it took, a Build takes the surplus.
  const planned = resumed ? withoutTomb(forecast) : forecast;
  const surplus = planned.total.food - 2 * city.population;
  const left = tomb ? Math.min(surplus, 0) : surplus;
  const tribute = !!view.players.find((p) => p.id === city.owner)?.food_tribute;
  /** This turn's orders change the growth forecast, so the core's own no longer stands. */
  const reforecast = changed || razing !== !!city.razing || tomb !== tombNow;
  const growth = growthProgress(city, reforecast ? {
    turnsToGrow: d.resistance > 0 || tribute ? null : d.food_stored + left >= d.growth_threshold ? 1 : left > 0 ? Math.max(1, Math.ceil((d.growth_threshold - d.food_stored) / left)) : null,
    surplus: left, razing,
  } : undefined);
  const cost = changed ? option?.cost : d.production_cost, stored = changed ? option?.production_stored ?? 0 : d.production_stored;
  /** Turns to finish what it builds; null with no output, or stalled. */
  const turns = !changed && d.production_stall ? null
    : resumed ? (cost && planned.total.production > 0 ? Math.max(1, Math.ceil((cost - stored) / planned.total.production)) : null)
    : changed ? (option && option.turns > 0 ? option.turns : null) : d.turns_to_complete;
  const taken = growth?.state === 'stagnant' && !razing
    ? foodTakenBy(city.name, { tomb, tribute, build: !!producing && nileBuildFood(planned) > 0 }) : null;
  return { producing, changed, option, planned, surplus, growth, taken, razing, reforecast, tomb, turns };
}

/** One row per city of yours, with the pending orders applied the way the city panel applies them. */
export function cityRows(view: PlayerView, orders: Order[]): CityRow[] {
  const tribute = !!view.players.find((p) => p.id === view.me)?.food_tribute;
  return view.cities.filter((c) => c.owner === view.me && c.detail).map((city) => {
    const d = city.detail!;
    const focus = cityAutomationFocus(city.id, view, orders);
    const faction = view.players.find((p) => p.id === city.owner)?.faction;
    const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
    const { producing, changed, option, planned, surplus, growth, taken, razing, turns } = plannedGrowth(view, city, orders);
    const yields: Yields = planned.total;
    const name = (item: ProductionItem) => item.kind === 'Improvement'
      ? improvementShortTitle(item, city.pos, view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource)
      : itemName(item, faction);
    let build: CityBuild | null = null;
    if (producing) {
      const active = !!d.producing || changed;
      const head = queue[0] ?? producing;
      build = {
        item: head, name: name(head), state: active ? 'building' : 'waiting', pending: changed,
        stored: changed ? option?.production_stored ?? 0 : d.production_stored,
        cost: changed ? option?.cost ?? 0 : d.production_cost ?? option?.cost ?? 0,
        turns: active ? turns : null,
      };
      if (head.kind === 'Project') {
        build.rate = projectRate(head.project, planned, faction, city.population, d);
        build.turns = null; build.cost = 0;
        if (head.project === 'Grow' && queue[1]) build.then = name(queue[1]);
      }
    }
    return {
      id: city.id, name: city.name, isCapital: city.is_capital, population: city.population,
      growth, growthText: razing ? 'Paused' : growthText(growth, tribute && d.resistance === 0, taken?.word), growthBad: growth?.state === 'starving' || growth?.state === 'shortage', foodNet: surplus,
      food: yields.food, production: yields.production, gold: yields.gold, science: yields.science,
      strength: city.strength, hp: city.hp, maxHp: city.max_hp, fort: fortName(city, faction), strengthRule: cityStrengthRule(city, faction, (view.players.find((p) => p.id === city.owner)?.era ?? 1) - 1),
      build, focus, idle: !producing && !focus,
    };
  });
}

const number = (row: CityRow, key: CitySortKey): number => {
  switch (key) {
    case 'population': return row.population;
    case 'food': return row.foodNet;
    case 'production': return row.production;
    case 'gold': return row.gold;
    case 'science': return row.science;
    case 'defence': return row.strength;
    // Idle cities need you most, so they come first when ascending; then the nearest to finishing; waiting and stalled last.
    case 'build': return row.idle ? -1 : row.build?.turns ?? Number.MAX_SAFE_INTEGER;
    default: return 0;
  }
};

/** Sorted by one column; ties fall back to name, so the order never jumps between equal rows. */
export function sortRows(rows: CityRow[], sort: CitySort): CityRow[] {
  const sign = sort.dir === 'asc' ? 1 : -1;
  return [...rows].sort((a, b) => (sort.key === 'name' ? sign * a.name.localeCompare(b.name, undefined, { numeric: true }) : sign * (number(a, sort.key) - number(b, sort.key))) || a.name.localeCompare(b.name, undefined, { numeric: true }));
}

/** Clicking a heading: the same column flips direction, a new one starts in its natural direction. */
export function nextSort(current: CitySort, key: CitySortKey): CitySort {
  return current.key === key ? { key, dir: current.dir === 'asc' ? 'desc' : 'asc' } : { key, dir: firstDirection(key) };
}
