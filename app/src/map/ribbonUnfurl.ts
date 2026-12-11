// A veteran's name ribbon unfurls once (#1469): the first time a unit that just earned its name is drawn, its ribbon
// opens from the middle over UNFURL_MS, then stays still (legatum-ui: no looping animation at rest). Map animations off
// or reduced motion: the ribbon is simply there. A unit first seen already named (a rival's veteran walking into view)
// does not unfurl: only a name that appears on a unit the viewer saw without one.
import type { UnitView } from '../types';

export const UNFURL_MS = 400;

/** Units of `next` that carry a name they did not have in `prev` (both the same viewer's units). */
export function newlyNamed(prev: readonly Pick<UnitView, 'id' | 'name'>[], next: readonly Pick<UnitView, 'id' | 'name'>[]): number[] {
  const before = new Map(prev.map((u) => [u.id, u.name ?? null]));
  return next.filter((u) => u.name && before.has(u.id) && !before.get(u.id)).map((u) => u.id);
}

/** How far a started unfurl is open at `ms` after it started, eased (0 closed, 1 open). */
export function unfurlAt(ms: number): number {
  const k = Math.min(1, Math.max(0, ms / UNFURL_MS));
  return 1 - Math.pow(1 - k, 3);
}
