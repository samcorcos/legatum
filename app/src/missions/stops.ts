// What "Keep going" needs to undo this turn's stops. Kept beside the orders, in the store and the pending-order save, never
// in them: the engine, the tape and an online host take orders, and a host refuses a long message.
import { BUILDING_STATS, IMPROVEMENT_INFO, UNIT_STATS } from '../data';
import type { CityId, Hex, Order, PlayerId, ProductionItem } from '../types';
import { missionOrder, sameSlot, type Slot } from './model';

/** An order with its place in the list the stop was given over. */
export interface Placed { at: number; order: Order }
/** What one stop changed: each affected city's orders before and after it, and the other orders it took out. */
export interface MissionStop extends Slot { cities: { city: CityId; had: Placed[]; left: Order[] }[]; gone: Placed[] }

/** The notes whose mission these orders still stop. */
export const liveStops = (stops: readonly MissionStop[], orders: readonly Order[]): MissionStop[] =>
  stops.filter((s) => missionOrder([...orders], s)?.city === null);

const whole = (n: unknown): boolean => Number.isInteger(n) && (n as number) >= 0;
const tile = (t: unknown): boolean => { const h = t as Hex | null; return Number.isInteger(h?.q) && Number.isInteger(h?.r); };
const knownItem = (x: unknown): boolean => {
  const i = x as ProductionItem | null;
  switch (i?.kind) {
    case 'Unit': return Object.hasOwn(UNIT_STATS, i.unit);
    case 'Building': return Object.hasOwn(BUILDING_STATS, i.building);
    case 'Wonder': return Object.hasOwn(BUILDING_STATS, i.building) && tile(i.tile);
    case 'Improvement': return Object.hasOwn(IMPROVEMENT_INFO, i.improvement) && tile(i.tile);
    case 'Project': return ['Gold', 'Science', 'Food', 'Grow'].includes(i.project);
    default: return false;
  }
};
/** One of the orders a stop can change in this city, whole. */
const cityOrder = (x: unknown, city: CityId): boolean => {
  const o = x as Order | null;
  switch (o?.type) {
    case 'SetProduction': case 'BuyItem': return o.city === city && knownItem(o.item);
    case 'SetProductionQueue': return o.city === city && Array.isArray(o.queue) && o.queue.every(knownItem);
    case 'BuyTile': return o.city === city && tile(o.tile);
    default: return false;
  }
};
/** One of the other orders a stop can take out, whole: a mission begun or moved, or the people's own act. */
const goneOrder = (x: unknown): boolean => {
  const o = x as Order | null;
  if (o?.type === 'PursueMission') return whole(o.chapter) && whole(o.route) && whole(o.city);
  if (o?.type !== 'Action') return false;
  switch (o.action?.action) {
    case 'Tomb': return typeof o.action.build === 'boolean';
    case 'RetireVeteran': return whole(o.action.unit);
    case 'Broadcast': case 'CallTheWild': return true;
    default: return false;
  }
};
const placed = (list: unknown, ok: (order: unknown) => boolean): boolean => Array.isArray(list) && list.every((p: Partial<Placed> | null) => whole(p?.at) && ok(p!.order));
const isStop = (x: unknown): x is MissionStop => {
  const s = x as Partial<MissionStop> | null;
  return whole(s?.chapter) && whole(s!.route) && placed(s!.gone, goneOrder) && Array.isArray(s!.cities)
    && s!.cities.every((c) => whole(c?.city) && placed(c.had, (o) => cityOrder(o, c.city)) && Array.isArray(c.left) && c.left.every((o) => cityOrder(o, c.city)));
};

/** One seat's notes as they come back from storage, for the orders that came back with them. A damaged one is dropped by itself. */
export function readStops(value: unknown, orders: readonly Order[]): MissionStop[] {
  const read = Array.isArray(value) ? value.filter(isStop) : [];
  return liveStops(read.filter((s, i) => read.findIndex((x) => sameSlot(x, s)) === i), orders);
}

const ONLINE_MEMORY = 'legatum.mission-stops.v1';
/** A guest's notes for the online game it plays: the host has its orders, and this browser the rest. One game, seat and turn. */
export function keepOnlineStops(gameId: string | null, player: PlayerId, turn: number, stops: readonly MissionStop[]): void {
  if (!gameId) return;
  try {
    if (stops.length) localStorage.setItem(ONLINE_MEMORY, JSON.stringify({ gameId, player, turn, stops }));
    else localStorage.removeItem(ONLINE_MEMORY);
  } catch { /* Without storage, only a reload loses them. */ }
}
export function onlineStops(gameId: string | null, player: PlayerId, turn: number, orders: readonly Order[]): MissionStop[] {
  try {
    const kept = JSON.parse(localStorage.getItem(ONLINE_MEMORY) ?? 'null') as { gameId: string; player: PlayerId; turn: number; stops: unknown } | null;
    return kept && kept.gameId === gameId && kept.player === player && kept.turn === turn ? readStops(kept.stops, orders) : [];
  } catch { return []; }
}
