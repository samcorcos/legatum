// A Mine drawn into its hills: one composed mining site per hex (a small working at the towns' world scale with
// its spoil heaps, cart track and scree, painted like the town art), cut by tools/art/mill_assets.py into
// terrain/library/mine.
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/mine/`;
export const SITE_COUNT = 4;

/**
 * World width of a site. Its working keeps the towns' world scale (worldScale.json: a door about 1.5 world
 * units): a working's door is about SITE_DOOR_PX of the 256 px canvas.
 */
export const SITE_W = HEX_SIZE * 0.6;
export const SITE_DOOR_PX = 18;

const sites: MillPiece[] = [];

function load(url: string, width: number): Promise<MillPiece | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: width, h: (width * img.naturalHeight) / img.naturalWidth });
    img.onerror = () => resolve(null);
    img.src = url;
  });
}

/** Called beside the tree library, before the first map draw. */
export async function loadMinePieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  const loaded = await Promise.all(Array.from({ length: SITE_COUNT }, (_, k) => load(`${base()}site-${String(k + 1).padStart(2, '0')}.png`, SITE_W)));
  sites.length = 0;
  for (const p of loaded) if (p) sites.push(p);
}

/** True when the mine can be drawn: its sprites and the tree library (the sprite pass that draws it) have loaded. */
export const minePiecesReady = () => sites.length > 0 && treesReady();

/** A mine hex's site, stable per tile, and its foot in world offsets from the hex centre. */
export function mineSite(tile: number, shift = 0): { piece: MillPiece; dx: number; dy: number } | null {
  if (!minePiecesReady()) return null;
  const piece = sites[Math.floor(rnd(tile, 0, 401) * sites.length) % sites.length];
  return { piece, dx: shift, dy: piece.h * 0.42 };
}

/** Trees (if any) on a mine hex give way where its site stands. */
export const mineClears = (dx: number, dy: number, shift = 0) => Math.hypot((dx - shift) / 1.35, dy) < HEX_SIZE * 0.42;
