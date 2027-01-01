// The Cities overview (user, 2026-10-17: "which cities have the highest population... which has the highest
// production"): one row per city of yours, every number read from the view, the same fields the city's own panel
// shows. `plannedGrowth` forecasts growth once this turn's orders apply; the rest picks, words and sorts.
import { growthProgress, nileBuildFood, projectRate, type GrowthProgress } from './cityProgress';
import { itemName, sameItem } from './data';
import { improvementShortTitle } from './improvements';
import { tileIndex } from './hex';
import { cityStrengthParts } from './combat';
import { effectiveProduction, isProductionOrder, productionQueue } from './orders';
import { foodTakenBy, tombOnAfterOrders } from './goalCities';
import { foodEaten, movesThisTurn, provinceOf, runsItself } from './provinces';
import { razeStep } from './razeOrders';
import { isOccupied } from './limitedWars';
import { cityAfterOrders } from './tombForecast';
import { waitingBuild, waitingTag } from './ui/forecastWarnings';
import { pendingSpend, type PendingSpend } from './ui/productionPurchases';
import type { Breakdown, CityView, Faction, Order, PlayerView, ProductionItem, Province, Yields } from './types';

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
  /** What `strength` is made of (the city panel's own tooltip). */
  strengthParts: Breakdown;
  build: CityBuild | null;
  /** What waits in its queue while nothing is in production, and for what: "starts when the turn ends", "waiting for Iron". `stuck`: it can't start when the turn ends. */
  waits?: { item: ProductionItem; name: string; tag: string; stuck: boolean };
  /** Held in a limited war, not yours: it builds nothing. */
  occupied?: boolean;
  /** A governor or a colony picks its builds, so an empty city never waits for you. */
  runsItself?: boolean;
  colony?: boolean;
  /** The governor picked what it builds now. */
  governed?: boolean;
  /** It needs a choice: nothing is chosen, or what waits can't start. The same test as the "Choose production" decision. */
  idle: boolean;
}

const plural = (n: number) => `${n} turn${n === 1 ? '' : 's'}`;

function growthText(g: GrowthProgress | null, taken: string | undefined): string {
  if (!g) return '—';
  switch (g.state) {
    case 'growing': return g.turns === null ? '—' : plural(g.turns);
    case 'starving': return g.turns === null ? 'Starving' : `Starving: −1 in ${plural(g.turns)}`;
    case 'resisting': return 'Paused';
    case 'shortage': return 'Short of Food';
    default: return taken ?? 'Not growing';
  }
}

function fortName(city: CityView, faction: Faction | undefined): string | null {
  if (!city.walls && city.walls_hp) return `Unfinished ${itemName({ kind: 'Building', building: 'Walls' }, faction)}`;
  const level = city.walls_level ?? Number(city.walls);
  return level ? `${itemName({ kind: 'Building', building: 'Walls' }, faction)}${level > 1 ? ` ${['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'][level]}` : ''}` : null;
}

/** A city's growth once this turn's orders apply (its build, a Raze, the Royal Tomb's Build or Pause), and what takes
 *  its surplus Food while it isn't growing. A build chosen this turn changes the worked tiles, so its preview yields
 *  stand in. */
export function plannedGrowth(view: PlayerView, standing: CityView, orders: readonly Order[]) {
  const city = cityAfterOrders(view, standing, orders);
  const d = city.detail!;
  const list = [...orders];
  const producing = effectiveProduction(list, city.id, d.producing);
  const pending = list.some((o) => isProductionOrder(o, city.id));
  const changed = pending && !(sameItem(producing, d.producing) || (!producing && !d.producing));
  const option = producing ? d.options.find((o) => sameItem(o.item, producing)) : undefined;
  const planned = changed ? (producing ? option?.yields ?? d.yields : d.idle_yields ?? d.yields) : d.yields;
  const surplus = planned.total.food - foodEaten(city);
  const raze = razeStep(city, orders), razing = raze === 'starting' || raze === 'on';
  const growth = growthProgress(city, changed || razing !== !!city.razing ? {
    turnsToGrow: d.resistance > 0 ? null : d.food_stored + surplus >= d.growth_threshold ? 1 : surplus > 0 ? Math.max(1, Math.ceil((d.growth_threshold - d.food_stored) / surplus)) : null,
    surplus, razing,
  } : undefined);
  /** Turns to finish what it builds; null with no output, or stalled. */
  const turns = changed ? (option && option.turns > 0 ? option.turns : null) : d.production_stall ? null : d.turns_to_complete;
  const taken = growth?.state === 'stagnant' && !razing
    ? foodTakenBy(city.name, { tomb: tombOnAfterOrders(view, orders), build: !!producing && nileBuildFood(planned) > 0 }) : null;
  return { producing, changed, option, planned, surplus, growth, taken, razing, turns, city };
}

/** One row per city of yours, with the pending orders applied the way the city panel applies them. */
export function cityRows(view: PlayerView, orders: Order[]): CityRow[] {
  let spend: PendingSpend | undefined;
  return view.cities.filter((c) => c.owner === view.me && c.detail).map((standing) => {
    const { producing, changed, option, planned, surplus, growth, taken, razing, turns, city } = plannedGrowth(view, standing, orders);
    const d = city.detail!;
    const occupied = isOccupied(city), self = !occupied && (runsItself(view, city) || movesThisTurn(orders, 'JoinProvince', city.id));
    const faction = view.players.find((p) => p.id === city.owner)?.faction;
    const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
    const yields: Yields = planned.total;
    const name = (item: ProductionItem) => item.kind === 'Improvement'
      ? improvementShortTitle(item, city.pos, view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource)
      : itemName(item, faction);
    const waiting = occupied || producing || !d.production_queue?.length ? null : waitingBuild(view, city, spend ??= pendingSpend(view, orders));
    let build: CityBuild | null = null;
    if (!occupied && producing) {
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
      growth: occupied ? null : growth,
      growthText: occupied ? 'Occupied' : razing ? 'Paused' : growthText(growth, taken?.word),
      growthBad: occupied ? false : (growth?.state === 'starving' || growth?.state === 'shortage'),
      foodNet: occupied ? 0 : surplus,
      food: occupied ? 0 : yields.food,
      production: occupied ? 0 : yields.production,
      gold: occupied ? 0 : yields.gold,
      science: occupied ? 0 : yields.science,
      strength: city.strength, hp: city.hp, maxHp: city.max_hp, fort: fortName(city, faction), strengthParts: cityStrengthParts(view, city),
      build, ...(waiting ? { waits: { item: waiting.item, name: name(waiting.item), tag: waitingTag(waiting), stuck: !!waiting.block } } : {}), occupied, runsItself: self, colony: d.colony, governed: !!d.governed && !changed,
      idle: !occupied && !producing && (!waiting || !!waiting.block) && !self && d.resistance === 0 && city.occupation_lock == null,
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

/** The Cities screen's groups in a game with provinces: the cities you run, then each province; one group without a heading otherwise. */
export interface CityGroup { key: string; title: string | null; province: Province | null; rows: CityRow[] }
export function cityGroups(view: PlayerView, rows: CityRow[]): CityGroup[] {
  const provinces = view.provinces?.provinces ?? [];
  if (!provinces.length) return [{ key: 'all', title: null, province: null, rows }];
  const placed = (row: CityRow) => !!provinceOf(view, row.id);
  const hand = view.provinces!.hand_run;
  const other = rows.filter((r) => !placed(r) && !hand.includes(r.id));
  return [
    { key: 'hand', title: 'Run by you', province: null, rows: rows.filter((r) => hand.includes(r.id)) },
    ...provinces.map((p) => ({ key: `p${p.id}`, title: p.name, province: p, rows: rows.filter((r) => p.cities.includes(r.id)) })),
    // Colonies choose for themselves, and an occupied city is not yours yet.
    { key: 'other', title: 'Colonies and occupied cities', province: null, rows: other },
  ].filter((g) => g.rows.length);
}

/** The province cities that may take an empty hand-run place, in the core's order: largest first. */
export const replacementRows = (view: PlayerView, rows: CityRow[]): CityRow[] =>
  (view.provinces?.replacements ?? []).flatMap((id) => rows.find((r) => r.id === id) ?? []);
