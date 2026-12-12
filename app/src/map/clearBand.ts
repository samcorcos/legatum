export type Box = { left: number; right: number; top: number; bottom: number };

/** Minimum clear height for a map card: below this its explanation and button are hidden. */
export const MIN_CARD_BAND = 160;

/**
 * The tallest vertical gap, `width` wide, inside `area` that no obstacle overlaps (12 px clear
 * of each), scanned across the map in 16 px steps. Ties go to the column nearest `nearX`.
 * Null when no band reaches MIN_CARD_BAND.
 */
export function clearBand(area: Box, width: number, obstacles: Box[], nearX: number): Box | null {
  const minTop = area.top + 8, maxBottom = area.bottom - 16;
  let best: (Box & { score: number; dist: number }) | null = null;
  for (let left = area.left + 8; left + width <= area.right - 8; left += 16) {
    const right = left + width;
    const blocks = obstacles
      .filter((o) => o.right > left && o.left < right && o.bottom > minTop && o.top < maxBottom)
      .map((o) => [o.top - 12, o.bottom + 12] as const)
      .sort((a, b) => a[0] - b[0]);
    let cursor = minTop;
    const gaps: Array<[number, number]> = [];
    for (const [t, b] of blocks) {
      if (t > cursor) gaps.push([cursor, t]);
      cursor = Math.max(cursor, b);
    }
    if (maxBottom > cursor) gaps.push([cursor, maxBottom]);
    const dist = Math.abs(left + width / 2 - nearX);
    for (const [top, bottom] of gaps) {
      const score = bottom - top;
      if (score < MIN_CARD_BAND) continue;
      if (!best || score > best.score || (score === best.score && dist < best.dist)) best = { left, right, top, bottom, score, dist };
    }
  }
  return best ? { left: best.left, right: best.right, top: best.top, bottom: best.bottom } : null;
}
