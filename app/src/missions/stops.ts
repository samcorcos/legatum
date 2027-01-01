// What "Keep going" needs to undo this turn's stops. Kept beside the orders, in the store and the pending-order save, never
// in them: the engine, the tape and an online host take orders, and a host refuses a long message.
import { decodeOrders } from '../orderDecoding';
import type { CityId, Order, PlayerId } from '../types';
import { missionOrder, sameSlot, type Slot } from './model';

/** An order with its place in the list the stop was given over. */
export interface Placed { at: number; order: Order }
/** What one stop changed: each affected city's orders before and after it, and the other orders it took out. */
export interface MissionStop extends Slot { cities: { city: CityId; had: Placed[]; left: Order[] }[]; gone: Placed[] }

/** The notes whose mission these orders still stop. */
export const liveStops = (stops: readonly MissionStop[], orders: readonly Order[]): MissionStop[] =>
  stops.filter((s) => missionOrder([...orders], s)?.city === null);

/** One seat's notes as they come back from storage, for the orders that came back with them. */
export function readStops(value: unknown, orders: readonly Order[]): MissionStop[] {
  const placed = (list: unknown): Placed[] => (list as Placed[]).flatMap(({ at, order }) => decodeOrders([order]).map((o) => ({ at: Number(at), order: o })));
  try {
    const read = (value as MissionStop[]).map((s): MissionStop => ({
      chapter: Number(s.chapter), route: Number(s.route), gone: placed(s.gone),
      cities: s.cities.map((c) => ({ city: Number(c.city), had: placed(c.had), left: decodeOrders(c.left) })),
    }));
    return liveStops(read.filter((s, i) => read.findIndex((x) => sameSlot(x, s)) === i), orders);
  } catch { return []; }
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
