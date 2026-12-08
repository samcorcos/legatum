// Fog-of-war discovery dissolve: when newly explored tiles appear on the player's map,
// a brief parchment veil (in the map's own unexplored tone) lifts smoothly off those hexes
// instead of snapping away on a single frame.
import type { Hex, PlayerView } from '../types';
import { hexAt } from '../hex';

/** How long the parchment veil takes to lift off newly explored tiles, in ms. */
export const FOG_REVEAL_MS = 380;
/** Cap on simultaneously dissolved tiles so bulk reveals (e.g. god view / map reload) never churn. */
export const MAX_FOG_REVEAL_TILES = 64;

/**
 * Newly explored hexes between `prev` and `next` for the same player and map.
 * Returns empty on initial load, seat/map switches, rollbacks, or bulk reveals (> MAX_FOG_REVEAL_TILES).
 */
export function newlyExploredHexes(
  prev: Pick<PlayerView, 'me' | 'turn' | 'width' | 'height' | 'tiles'> | null,
  next: Pick<PlayerView, 'me' | 'turn' | 'width' | 'height' | 'tiles'>,
): Hex[] {
  if (!prev) return [];
  if (prev.me !== next.me || prev.width !== next.width || prev.height !== next.height) return [];
  if (next.turn < prev.turn) return [];
  if (prev.tiles.length !== next.tiles.length) return [];

  let prevExplored = 0;
  const out: Hex[] = [];
  for (let i = 0; i < next.tiles.length; i++) {
    const was = !!prev.tiles[i]?.explored;
    if (was) {
      prevExplored++;
      continue;
    }
    if (next.tiles[i]?.explored) {
      if (out.length >= MAX_FOG_REVEAL_TILES) return [];
      out.push(hexAt(i, next.width));
    }
  }
  return prevExplored > 0 ? out : [];
}

/** Veil opacity at `ms` after discovery (ease-out fade from 0.85 to 0), or null once finished. */
export function fogRevealAlpha(ms: number): number | null {
  if (!(ms >= 0) || ms >= FOG_REVEAL_MS) return null;
  const k = ms / FOG_REVEAL_MS;
  return 0.85 * (1 - k) * (1 - k);
}
