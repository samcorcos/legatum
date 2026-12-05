// A Lumber Mill drawn into the map's own forest: a sawmill among the trees and some trees felled into log
// stacks, painted in the tree library's style (terrain/library/mill, cut by tools/art/mill_assets.py).
import { HEX_SIZE } from './grid';
import { treesReady } from './forest';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/mill/`;
const LOG_COUNT = 8;
const SAWMILL_COUNT = 3;

/** World widths: a log stack is about a tree's crown across; the sawmill sits at the towns' building scale. */
export const LOGS_W = HEX_SIZE * 0.3;
export const SAWMILL_W = HEX_SIZE * 0.62;

export type MillPiece = { img: HTMLImageElement; w: number; h: number };
const logs: MillPiece[] = [];
const sawmills: MillPiece[] = [];

function load(url: string, width: number): Promise<MillPiece | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: width, h: (width * img.naturalHeight) / img.naturalWidth });
    img.onerror = () => resolve(null);
    img.src = url;
  });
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
 * sawmill stands, a log stack for about a third of those round it, otherwise a tree as before.
 */
export function millTreeRole(dx: number, dy: number, pick: number): 'tree' | 'clear' | 'logs' {
  const r = Math.hypot(dx / 1.35, dy);
  if (r < HEX_SIZE * 0.34) return 'clear';
  if (r < HEX_SIZE * 0.62 && pick < 0.38) return 'logs';
  return 'tree';
}
