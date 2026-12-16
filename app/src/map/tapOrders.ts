import { hexEq } from '../hex';
import type { Hex } from '../types';

/** An uncommitted preview belongs to one unit, seat, turn and attack mode. */
export type TapOrder = { unit: number; seat: number; turn: number; mode: 'normal' | 'ranged' | 'move'; target: Hex };
export function sameOrderContext(a: TapOrder, b: Omit<TapOrder, 'target'>): boolean {
  return a.unit === b.unit && a.seat === b.seat && a.turn === b.turn && a.mode === b.mode;
}

/** Selecting the unit's own tile cycles selection. A different destination always starts a new preview. */
export function tapOrder(previous: TapOrder | null, context: Omit<TapOrder, 'target'> | null, origin: Hex | null, target: Hex):
  { action: 'select' } | { action: 'preview' | 'confirm'; order: TapOrder } {
  if (!context || !origin || hexEq(origin, target)) return { action: 'select' };
  const order = { ...context, target };
  return { action: previous && sameOrderContext(previous, context) && hexEq(previous.target, target) ? 'confirm' : 'preview', order };
}

/** Where the tap that made a preview landed, and where the map stood then. */
export type PreviewTap = { point: { x: number; y: number }; cam: { x: number; y: number; zoom: number } };

/**
 * A phone's map glides after a preview so the tapped tile clears its card, which leaves another tile under the
 * finger. A second tap at the same place on the screen still means the previewed tile. A map that has not moved
 * is hit-tested as usual.
 */
export function retapsPreview(made: PreviewTap | null, point: PreviewTap['point'], cam: PreviewTap['cam']): boolean {
  if (!made || (made.cam.x === cam.x && made.cam.y === cam.y && made.cam.zoom === cam.zoom)) return false;
  return Math.hypot(point.x - made.point.x, point.y - made.point.y) <= 16;
}
