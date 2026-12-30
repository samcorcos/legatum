import type { Box } from '../map/placeCard';

/** Nearest unobscured tile center, including a margin for its city label and arrival motion: one distance for every
 * side, or how far each side reaches from the center.
 * Candidate coordinates are the screen edges and obstacle edges: any nearest free point lies
 * on one of those boundaries (or at the original coordinate). No camera movement if already clear.
 * `from`: where the tile is now. Of two points about as near the origin, the one nearer to it wins.
 */
export function visibleTilePoint(origin: { x: number; y: number }, margin: number | Box, area: Box, obstacles: Box[], from?: { x: number; y: number }) {
  const m = typeof margin === 'number' ? { left: margin, top: margin, right: margin, bottom: margin } : margin;
  const left = area.left + m.left, right = area.right - m.right;
  const top = area.top + m.top, bottom = area.bottom - m.bottom;
  if (left > right || top > bottom) return null;
  const clampX = (x: number) => Math.max(left, Math.min(right, x));
  const clampY = (y: number) => Math.max(top, Math.min(bottom, y));
  const xs = [clampX(origin.x), left, right, ...obstacles.flatMap((b) => [b.left - m.right, b.right + m.left])];
  const ys = [clampY(origin.y), top, bottom, ...obstacles.flatMap((b) => [b.top - m.bottom, b.bottom + m.top])];
  let best: { x: number; y: number } | null = null, distance = Infinity;
  for (const x of xs) for (const y of ys) {
    if (x < left || x > right || y < top || y > bottom) continue;
    if (obstacles.some((b) => x + m.right > b.left && x - m.left < b.right && y + m.bottom > b.top && y - m.top < b.bottom)) continue;
    const d = Math.hypot(x - origin.x, y - origin.y) + (from ? Math.hypot(x - from.x, y - from.y) / 10 : 0);
    if (d < distance) { best = { x, y }; distance = d; }
  }
  return best;
}

/** What a pixel of room round a tile is worth, in pixels of the way there. */
const ROOM_WORTH = 1.5;
/** The place with the most room for the least way: the one with all of its `room`, unless a nearer one with a little less will do, down to the `least` room. */
export function nearestWithRoom(origin: { x: number; y: number }, room: number, least: number, place: (room: number) => { x: number; y: number } | null) {
  let best: { x: number; y: number } | null = null, price = Infinity;
  for (let r = Math.max(room, least); ; r = Math.max(least, r - 4)) {
    const at = place(r), p = at ? Math.hypot(at.x - origin.x, at.y - origin.y) + ROOM_WORTH * (room - r) : Infinity;
    if (p < price) { best = at; price = p; }
    if (r <= least) return best;
  }
}

type Place = (room: number) => { x: number; y: number } | null;
/** The same by the first of `places` that finds any: a city with its banner clear, however little the room round it, before its tile alone. */
export function firstWithRoom(origin: { x: number; y: number }, room: number, least: number, places: readonly Place[]) {
  for (const place of places) {
    const at = nearestWithRoom(origin, room, least, place);
    if (at) return at;
  }
  return null;
}

/** The right-hand panels that cover the map. The race and turn wrappers are transparent and span more than their controls,
 * so the 3D map counts the race's own two parts: the map between the Age cards and the edge of Missions is open. */
export const coverRails = (table: boolean, inspecting: boolean) =>
  `${table || inspecting ? '.leader-ribbon, .sidebar-scroll' : '.vp'}, ${inspecting ? '.hud-bottom-right' : '.seatbar > *'}`;
