// Which cached terrain chunks to keep and which lower levels may stand in for a chunk that is not
// drawn yet. Pure bookkeeping (no canvas), so the rules are unit tested in chunkCache.test.ts.

/** Fewest chunks the cache may hold: about 110 MB of canvases. */
export const MAX_CHUNKS = 110;
/**
 * Maximum distinct zoom levels kept in the cache (excluding the stand-in layer and any level with pinned
 * chunks). Zooming across all 9 levels would otherwise leave dozens of half-filled stale zoom buckets
 * occupying canvas memory until the global chunk cap is hit.
 */
export const MAX_CACHED_LEVELS = 3;
/** Room kept beyond the chunks the current view needs, so a pan never evicts what it is about to show. */
export const CACHE_SLACK = 16;
/**
 * How many levels (about 1.4x each) below the current one a chunk may be and still stand in for a missing
 * one. A chunk drawn for a much smaller scale has its pixel-floored strokes (borders, grid, coast) far too
 * fat when stretched over the view, which showed as chunk-shaped blotches of fat blue borders (playtest
 * 8.9.2). A chunk drawn for a larger scale only shrinks, so it is fine at any distance.
 */
export const FALLBACK_SPAN = 3;

export interface CacheEntry {
  key: string;
  level: number;
  /** Frame the chunk was last rendered or blitted as part of the view (not as a stand-in). */
  used: number;
  /** Needed now: the current level's visible chunks and the ring around them. */
  pinned: boolean;
}

/** The cache's size limit for a view that pins `pinned` chunks: never below the base, never tight around the view. */
export function cacheLimit(pinned: number, base = MAX_CHUNKS): number {
  return Math.max(base, pinned + CACHE_SLACK);
}

/**
 * Keys to drop to bring the cache within both `maxLevels` distinct zoom levels and `limit` total chunks:
 * the sparsest (then oldest) zoom levels beyond `maxLevels` are dropped first, then oldest individual chunks among
 * those that are not pinned. The kept level (the stand-in layer) and pinned chunks are never dropped.
 */
export function evictionPlan(
  entries: readonly CacheEntry[],
  limit: number,
  keepLevel: number,
  maxLevels = MAX_CACHED_LEVELS,
): string[] {
  const dropped = new Set<string>();

  // 1. Cap distinct non-stand-in zoom levels: drop unpinned chunks from the sparsest, then least recently used, levels.
  if (maxLevels > 0) {
    const levelLastUsed = new Map<number, number>();
    const levelSize = new Map<number, number>();
    const pinnedLevels = new Set<number>();
    for (const e of entries) {
      if (e.level === keepLevel) continue;
      if (e.pinned) pinnedLevels.add(e.level);
      levelSize.set(e.level, (levelSize.get(e.level) ?? 0) + 1);
      const prev = levelLastUsed.get(e.level);
      if (prev === undefined || e.used > prev) levelLastUsed.set(e.level, e.used);
    }
    if (levelLastUsed.size > maxLevels) {
      // The levels holding fewest chunks go first, then the oldest. A slow machine's zoom paints a chunk or two of a
      // level it passes through, and those are the newest levels: dropping by age alone threw out the complete levels
      // the zoom had started from (issue #685), the very ones that stand in once it rests.
      const evictableLevels = [...levelLastUsed.entries()]
        .filter(([lv]) => !pinnedLevels.has(lv))
        .sort((a, b) => levelSize.get(a[0])! - levelSize.get(b[0])! || a[1] - b[1]);
      let excess = levelLastUsed.size - maxLevels;
      const dropLevels = new Set<number>();
      for (const [lv] of evictableLevels) {
        if (excess <= 0) break;
        dropLevels.add(lv);
        excess--;
      }
      if (dropLevels.size > 0) {
        for (const e of entries) {
          if (!e.pinned && dropLevels.has(e.level)) dropped.add(e.key);
        }
      }
    }
  }

  // 2. Cap total chunks: drop oldest unpinned non-stand-in chunks if still over `limit`.
  const remaining = entries.length - dropped.size;
  const over = remaining - limit;
  if (over > 0) {
    const extra = entries
      .filter((e) => !dropped.has(e.key) && !e.pinned && e.level !== keepLevel)
      .sort((a, b) => a.used - b.used)
      .slice(0, over);
    for (const e of extra) dropped.add(e.key);
  }

  return [...dropped];
}

/**
 * Levels that may be blitted under the current level while its chunks fill in, farthest first: the stand-in
 * layer (the whole map, always cached, drawn for a typical zoom, so a view is never blank), then every other
 * cached level that is finer than the current one or at most `FALLBACK_SPAN` levels coarser, the nearest in
 * scale on top (a finer level over a coarser one at equal distance). A quick zoom leaves several levels half
 * filled, and each covers what the others miss. The overview level itself needs no stand-in.
 */
export function fallbackLevels(level: number, present: Iterable<number>, overview: number, standIn: number): number[] {
  const out: number[] = [];
  if (level !== overview) out.push(standIn);
  const near = [...new Set(present)].filter((l) => l >= 0 && l !== level && l !== standIn && (l > level || level - l <= FALLBACK_SPAN));
  near.sort((a, b) => Math.abs(b - level) - Math.abs(a - level) || a - b);
  return out.concat(near);
}

/**
 * The level whose chunk shows at a point, as the frame drew it: the current level's where it has landed, else the topmost
 * stand-in of `under` (`fallbackLevels`) that covers it; null with no chunk there. `keyAt` names a level's chunk at the point.
 */
export function shownLevel(chunks: ReadonlyMap<string, { stale: boolean }>, level: number, under: readonly number[], standIn: number, keyAt: (level: number) => string): number | null {
  if (chunks.has(keyAt(level))) return level;
  for (let i = under.length - 1; i >= 0; i--) {
    const chunk = chunks.get(keyAt(under[i]));
    if (chunk && (!chunk.stale || under[i] === standIn)) return under[i];
  }
  return null;
}

/**
 * Whether the terrain cache paints one more stage of a chunk now. A forced caller always gets its first stage (the map
 * must fill in however slow the machine); after that, and for a caller that is not forced, a stage runs only if it is
 * expected to end inside the budget, `stageMs` being what a stage has cost lately.
 */
export function stageFits(ran: number, force: boolean, spentMs: number, stageMs: number, limitMs: number): boolean {
  if (force && ran === 0) return true;
  return spentMs + stageMs <= limitMs;
}

/**
 * Whether chunks painted between frames are worth a redraw of the map now. A machine that paints fast shows each one
 * as it lands. A slow one pays more for the redraw than for the chunk, so it shows them `batchMs` apart, and at once
 * when the view has no more to come (`more`).
 */
export function showLanded(more: boolean, slow: boolean, sinceDrawMs: number, batchMs: number): boolean {
  return !more || !slow || sinceDrawMs >= batchMs;
}

/**
 * The level to draw while a zoom gesture runs and the level in use (`cur`) no longer scales to the view.
 * Nothing changes until the level in use is complete, so the one left behind is a finished stand-in. Then it
 * goes straight toward the level the zoom wants and does not stop at each one on the way: every level passed
 * through was a whole view of chunks painted for a few frames' use. Zooming in, it goes at most `FALLBACK_SPAN`
 * levels at once, the farthest a coarser level may stand in from; zooming out there is no limit, since a finer
 * level only shrinks.
 */
export function gestureLevel(cur: number, wanted: number, missing: number): number {
  if (missing > 0 || wanted === cur) return cur;
  return wanted > cur ? Math.min(wanted, cur + FALLBACK_SPAN) : wanted;
}

/** Cached chunk coordinates touched by changed world rectangles and their painting reach.
 * Enumerate locally even for large batches: 401 clustered fog changes must not invalidate
 * every cached level across the whole map. Upper edges are exclusive, like the painter.
 */
export function affectedChunkKeys(rects: readonly (readonly [number, number, number, number])[], levels: ReadonlyMap<number, number>, margin: number): Set<string> {
  const keys = new Set<string>();
  for (const [level, width] of levels) for (const [x0, y0, x1, y1] of rects) {
    for (let y = Math.floor((y0 - margin) / width); y < Math.ceil((y1 + margin) / width); y++) {
      for (let x = Math.floor((x0 - margin) / width); x < Math.ceil((x1 + margin) / width); x++) keys.add(`${level}:${x}:${y}`);
    }
  }
  return keys;
}
