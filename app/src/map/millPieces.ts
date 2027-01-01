// A Lumber Mill's painted sawmill, which stands in on the 3D map while its model is missing
// (terrain/library/mill, cut by tools/art/mill_assets.py).
import { counted } from './artWait';
import { HEX_SIZE, neighborIndex } from './grid';
import { treesReady } from './forest';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/mill/`;
const SAWMILL_COUNT = 3;

/**
 * World widths. The sawmill keeps the towns' world scale (worldScale.json: a door about 1.5 world units, a
 * house about 7 tall): its sprites' doors are about 17 px of the 160 px canvas.
 */
export const SAWMILL_W = HEX_SIZE * 0.4;
export const SAWMILL_DOOR_PX = 17;
/** How far a sawmill steps sideways, away from a city banner, on a hex just above a city (its NW or NE neighbour). */
export const BANNER_SHIFT = HEX_SIZE * 0.22;
/** That step for one hex: away from the city on its NW or NE, if there is one. */
export function bannerShift(tile: number, w: number, h: number, isCity: (tile: number) => boolean): number {
  const city = (e: number) => { const j = neighborIndex(tile, e, w, h); return j >= 0 && isCity(j); };
  return city(1) ? -BANNER_SHIFT : city(2) ? BANNER_SHIFT : 0;
}

export type MillPiece = { img: HTMLImageElement; w: number; h: number };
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
  const s = await Promise.all(Array.from({ length: SAWMILL_COUNT }, (_, k) => load(name('sawmill', k + 1), SAWMILL_W)));
  sawmills.length = 0;
  for (const p of s) if (p) sawmills.push(p);
}

/** True when the mill can be drawn into its wood: its own sprite and the forest's trees have loaded. */
export const millPiecesReady = () => sawmills.length > 0 && treesReady();
export const millSawmill = (tile: number) => sawmills[tile % sawmills.length];
