// Where a map card (tile info, battle forecast) goes: beside the hovered hex, never over it, never
// over the selected unit, and inside the map. Tries right, left, below, above, in that order, except
// that with a route shown (`from` = the selected unit, `route` = the tiles it walks) the sides facing
// away from the unit come first and the side covering the fewest route tiles wins: the card never
// hides the line it is forecasting.
export type Box = { left: number; top: number; right: number; bottom: number };

export function placeCard(
  hex: { x: number; y: number; r: number },
  size: { width: number; height: number },
  area: Box,
  avoid: Box[] = [],
  route?: { from: { x: number; y: number }; tiles: Box[] },
): { left: number; top: number } {
  const gap = 10;
  const clampY = (top: number) => Math.max(area.top + 8, Math.min(area.bottom - size.height - 8, top));
  const clampX = (left: number) => Math.max(area.left + 8, Math.min(area.right - size.width - 8, left));
  const hexBox = { left: hex.x - hex.r, right: hex.x + hex.r, top: hex.y - hex.r, bottom: hex.y + hex.r };
  const sides = [
    { dx: 1, dy: 0, left: hex.x + hex.r + gap, top: clampY(hex.y - size.height / 2) },
    { dx: -1, dy: 0, left: hex.x - hex.r - gap - size.width, top: clampY(hex.y - size.height / 2) },
    { dx: 0, dy: 1, left: clampX(hex.x - size.width / 2), top: hex.y + hex.r + gap },
    { dx: 0, dy: -1, left: clampX(hex.x - size.width / 2), top: hex.y - hex.r - gap - size.height },
  ];
  // Facing away from the unit: the side whose direction agrees most with unit -> hex comes first (stable sort keeps the default order on ties).
  const away = route ? { x: hex.x - route.from.x, y: hex.y - route.from.y } : null;
  const candidates = away ? [...sides].sort((a, b) => (b.dx * away.x + b.dy * away.y) - (a.dx * away.x + a.dy * away.y)) : sides;
  const box = (c: { left: number; top: number }) => ({ left: c.left, top: c.top, right: c.left + size.width, bottom: c.top + size.height });
  const hits = (a: Box, b: Box) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  const inside = (b: Box) => b.left >= area.left && b.right <= area.right && b.top >= area.top && b.bottom <= area.bottom;
  const ok = candidates.filter((c) => inside(box(c)) && !hits(box(c), hexBox));
  const clear = ok.filter((c) => !avoid.some((a) => hits(box(c), a)));
  const covered = (c: { left: number; top: number }) => route?.tiles.filter((t) => hits(box(c), t)).length ?? 0;
  const best = clear.reduce<(typeof clear)[number] | undefined>((b, c) => (!b || covered(c) < covered(b) ? c : b), undefined);
  const pick = best ?? ok[0] ?? { left: clampX(candidates[0].left), top: clampY(candidates[0].top) };
  return { left: pick.left, top: pick.top };
}
