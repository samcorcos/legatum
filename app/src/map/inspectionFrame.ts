import { visibleTilePoint } from '../celebrate/visibleTile';
import type { Point } from './gestures';
import type { Box } from './placeCard';

/** Selection reveal only. A pointy hex is narrower than its height.
 * Reserve the actual ring. */
export function inspectionFrame(origin: Point, radius: number, area: Box, panels: Box[]) {
  const half = Math.ceil(radius * Math.sqrt(3) / 2) + 4;
  const top = Math.ceil(radius) + 4 - half;
  return visibleTilePoint(origin, half, {...area, top: area.top + top, bottom: area.bottom - top},
    panels.map(p => ({...p, top: p.top - top, bottom: p.bottom + top})));
}
