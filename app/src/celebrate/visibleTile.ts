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
