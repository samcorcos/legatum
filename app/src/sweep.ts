import type { Hex } from './types';
import { distance, toOffset } from './hex';

/**
 * The map order of the Return queue and of the move-on after an order (user, 2026-12-16: "start somewhere and work
 * your way across"). Items with no place on the map (`at: null`) count as distance 0, so they fall back to id order.
 */
export type Spot = { id: number; at: Hex | null; kind?: string };

const gap = (a: Hex | null, b: Hex | null) => (a && b ? distance(a, b) : 0);

/**
 * Nearest to `from` (same tile first). On a tie, the same `kind` as the item just answered comes first (an aircraft after
 * an aircraft, so a land unit in the same city never splits two Bombers), then the lowest id. With no `from`, the start
 * of `sweepOrder`.
 */
export function nearest<T extends Spot>(items: readonly T[], from: Hex | null, kind?: string): T | undefined {
  if (!from) return sweepOrder(items)[0];
  const rank = (it: T) => gap(it.at, from) * 2 + (kind !== undefined && it.kind !== kind ? 1 : 0);
  let best: T | undefined;
  for (const it of items) {
    if (!best) { best = it; continue; }
    const d = rank(it) - rank(best);
    if (d < 0 || (d === 0 && it.id < best.id)) best = it;
  }
  return best;
}

/**
 * A fixed tour of the items: start at the west-most (then north-most, then lowest id), then always the nearest item
 * not yet visited. It depends only on the items, so stepping past an unanswered item walks the whole tour
 * without bouncing between two neighbours.
 */
export function sweepOrder<T extends Spot>(items: readonly T[]): T[] {
  const left = [...items];
  if (!left.length) return [];
  const west = (it: T) => (it.at ? toOffset(it.at) : [0, 0]);
  left.sort((a, b) => west(a)[0] - west(b)[0] || west(a)[1] - west(b)[1] || a.id - b.id);
  const out = [left.shift()!];
  while (left.length) {
    const last = out[out.length - 1];
    const next = nearest(left, last.at, last.kind)!;
    left.splice(left.indexOf(next), 1);
    out.push(next);
  }
  return out;
}

/**
 * What comes after `current`: if it is still waiting, the item after it in the tour (wrapping); once it is answered
 * (no longer among `items`), the waiting item nearest to where it was (`from`), preferring its `kind` on a tie.
 */
export function sweepNext<T extends Spot>(items: readonly T[], current: T | undefined, from: Hex | null, kind?: string): T | undefined {
  if (current) {
    const tour = sweepOrder(items);
    const i = tour.indexOf(current);
    if (i >= 0) return tour[(i + 1) % tour.length];
  }
  return nearest(items, from, kind);
}
