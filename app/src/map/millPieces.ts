// A Lumber Mill drawn into the map's own forest: a sawmill among the trees and some trees felled into log
// stacks, painted in the tree library's style (terrain/library/mill, cut by tools/art/mill_assets.py).
import { counted } from './artWait';
import { HEX_SIZE, neighborIndex } from './grid';
import { treesReady } from './forest';
import { rnd } from './noise';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/mill/`;
const LOG_COUNT = 8;
const SAWMILL_COUNT = 3;

/**
 * World widths. The sawmill keeps the towns' world scale (worldScale.json: a door about 1.5 world units, a
 * house about 7 tall): its sprites' doors are about 17 px of the 160 px canvas. A log stack is a little
 * narrower than a tree's crown.
 */
export const SAWMILL_W = HEX_SIZE * 0.4;
export const SAWMILL_DOOR_PX = 17;
export const LOGS_W = HEX_SIZE * 0.22;
/** How far a sawmill steps sideways, away from a city banner, on a hex just above a city (its NW or NE neighbour). */
export const BANNER_SHIFT = HEX_SIZE * 0.22;
/** That step for one hex: away from the city on its NW or NE, if there is one. */
export function bannerShift(tile: number, w: number, h: number, isCity: (tile: number) => boolean): number {
  const city = (e: number) => { const j = neighborIndex(tile, e, w, h); return j >= 0 && isCity(j); };
  return city(1) ? -BANNER_SHIFT : city(2) ? BANNER_SHIFT : 0;
}

export type MillPiece = { img: HTMLImageElement; w: number; h: number };
const logs: MillPiece[] = [];
const sawmills: MillPiece[] = [];

function load(url: string, width: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: width, h: (width * img.naturalHeight) / img.naturalWidth });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadMillPieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  const name = (stem: string, n: number) => `${base()}${stem}-${String(n).padStart(2, '0')}.png`;
  const l = await Promise.all(Array.from({ length: LOG_COUNT }, (_, k) => load(name('logs', k + 1), LOGS_W)));
  const s = await Promise.all(Array.from({ length: SAWMILL_COUNT }, (_, k) => load(name('sawmill', k + 1), SAWMILL_W)));
  logs.length = 0;
  sawmills.length = 0;
  for (const p of l) if (p) logs.push(p);
  for (const p of s) if (p) sawmills.push(p);
}

/** True when the mill can be drawn into its wood: its own sprites and the forest's trees have loaded. */
export const millPiecesReady = () => sawmills.length > 0 && logs.length > 0 && treesReady();
export const millSawmill = (tile: number) => sawmills[tile % sawmills.length];
export const millLogs = () => logs;

/**
 * What one of a mill hex's own trees becomes, by its world offset from the hex centre: cleared where the
 * sawmill stands, a log stack for about half of those round it, otherwise a tree as before.
 */
export function millTreeRole(dx: number, dy: number, pick: number, shift = 0): 'tree' | 'clear' | 'logs' {
  if (Math.hypot((dx - shift) / 1.35, dy) < HEX_SIZE * 0.26) return 'clear';
  const r = Math.hypot(dx / 1.35, dy);
  if (r < HEX_SIZE * 0.66 && pick < 0.5) return 'logs';
  return 'tree';
}

/**
 * A tree's stable picks on a mill hex, keyed by its world position (not its index in the forest list, which
 * shifts when distant land is explored): the 0..1 roll for `millTreeRole` and which log stack it becomes.
 */
export function millTreePick(x: number, y: number): { pick: number; log: number } {
  const ix = Math.round(x * 4), iy = Math.round(y * 4);
  return { pick: rnd(ix, iy, 311), log: Math.floor(rnd(ix, iy, 313) * LOG_COUNT) };
}
