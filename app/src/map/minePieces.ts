// A Mine drawn into its hills: one small working (an adit, a headframe, an ore house or a horse whim) at the
// towns' world scale and a few spoil heaps round it, painted in the tree library's style
// (terrain/library/mine, cut by tools/art/mill_assets.py).
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/mine/`;
export const HEAP_COUNT = 7;
export const WORKS_COUNT = 4;

/**
 * World widths. The working keeps the towns' world scale (worldScale.json: a door about 1.5 world units):
 * the ore house's door is about 16 px of its 160 px canvas, like the sawmill's. A heap is about a house across.
 */
export const WORKS_W = HEX_SIZE * 0.4;
export const WORKS_DOOR_PX = 16;
export const HEAP_W = HEX_SIZE * 0.24;
export const HEAPS_PER_MINE = 5;

const heaps: MillPiece[] = [];
const works: MillPiece[] = [];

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
  const name = (stem: string, n: number) => `${base()}${stem}-${String(n).padStart(2, '0')}.png`;
  const h = await Promise.all(Array.from({ length: HEAP_COUNT }, (_, k) => load(name('heap', k + 1), HEAP_W)));
  const w = await Promise.all(Array.from({ length: WORKS_COUNT }, (_, k) => load(name('works', k + 1), WORKS_W)));
  heaps.length = 0;
  works.length = 0;
  for (const p of h) if (p) heaps.push(p);
  for (const p of w) if (p) works.push(p);
}

/** True when the mine can be drawn: its sprites and the tree library (the sprite pass that draws it) have loaded. */
export const minePiecesReady = () => works.length > 0 && heaps.length > 0 && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type MineSpot = { piece: MillPiece; dx: number; dy: number };

/**
 * A mine hex's pieces, stable per tile: the working near the centre (stepped `shift` sideways away from a city
 * banner) and five spoil heaps of mixed sizes gathered round it, each at its own angle, so the hex reads as a
 * worked hillside rather than one lone building.
 */
export function mineLayout(tile: number, shift = 0): MineSpot[] {
  if (!minePiecesReady()) return [];
  const w = works[Math.floor(rnd(tile, 0, 401) * works.length) % works.length];
  const out: MineSpot[] = [{ piece: w, dx: shift, dy: w.h * 0.35 }];
  const start = rnd(tile, 1, 402) * Math.PI * 2;
  for (let k = 0; k < HEAPS_PER_MINE; k++) {
    const a = start + (k * Math.PI * 2) / HEAPS_PER_MINE + (rnd(tile, k, 403) - 0.5) * 0.7;
    const r = HEX_SIZE * (0.3 + rnd(tile, k, 404) * 0.2);
    const base = heaps[Math.floor(rnd(tile, k, 405) * heaps.length) % heaps.length];
    const size = 0.85 + rnd(tile, k, 406) * 0.45;
    const heap = { img: base.img, w: base.w * size, h: base.h * size };
    out.push({ piece: heap, dx: Math.cos(a) * r * 1.2 + shift, dy: Math.sin(a) * r * 0.75 + heap.h * 0.3 });
  }
  return out;
}

/** Trees (if any) on a mine hex give way near its centre, where the working and its heaps stand. */
export const mineClears = (dx: number, dy: number, shift = 0) => Math.hypot((dx - shift) / 1.35, dy) < HEX_SIZE * 0.55;
