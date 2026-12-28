import { guardRange, isFighter } from '../airText';
import { isHealing, type Hold } from '../airWing';
import { tileIndex, within } from '../hex';
import { pendingAirOrder } from '../orders';
import type { Order, PlayerView } from '../types';
import type { LensTile } from './lenses';

/** Potential coverage, not a forecast of enemy orders. A Fighter may spend its one engagement elsewhere. */
export function airCoverage(view: PlayerView, orders: Order[], held?: Hold): LensTile[] {
  const counts = new Map<number, number>();
  for (const plane of view.aircraft ?? []) {
    if (plane.owner !== view.me || !isFighter(plane.kind)) continue;
    const order = pendingAirOrder(orders, plane.id);
    // Rebases and upgrades resolve after combat, so use the current base and range.
    if (order ? ['AirStrike', 'AirHeal', 'DisbandUnit'].includes(order.type) : isHealing(held, plane)) continue;
    const base = view.cities.find((c) => c.owner === view.me && c.id === plane.city);
    if (!base) continue;
    for (const hex of within(base.pos, guardRange(plane.kind))) {
      const index = tileIndex(hex, view.width, view.height);
      if (view.tiles[index]?.explored) counts.set(index, (counts.get(index) ?? 0) + 1);
    }
  }
  return Array.from(counts, ([index, fighters]) => ({ index, fighters, faded: false }));
}
