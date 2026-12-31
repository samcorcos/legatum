import { visibleTilePoint } from '../celebrate/visibleTile';
import type { Point } from './gestures';
import type { Box } from './placeCard';

/** Selection reveal only. A pointy hex is narrower than its height.
 * Reserve the actual ring, with the city's sign (how far it reaches from the tile) where both fit. */
export function inspectionFrame(origin: Point, radius: number, area: Box, panels: Box[], sign?: Box | null) {
  const half = Math.ceil(radius * Math.sqrt(3) / 2) + 4, tall = Math.ceil(radius) + 4;
  const both = sign && { left: Math.max(half, sign.left), right: Math.max(half, sign.right), top: Math.max(tall, sign.top), bottom: Math.max(tall, sign.bottom) };
  return both && visibleTilePoint(origin, both, area, panels)
    || visibleTilePoint(origin, { left: half, right: half, top: tall, bottom: tall }, area, panels);
}
