// A Mine drawn into its hills: one small working at the towns' world scale with spoil heaps and a few details
// (a cart track, timber, a retaining wall, scree) scattered round it on the hill, painted like the town art
// (terrain/library/mine, cut by tools/art/mill_assets.py at one scale for the whole sheet).
import { counted } from './artWait';
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/mine/`;
export const MINE_SETS = { works: 4, heap: 4, detail: 4 } as const;

/**
 * World units per sprite pixel, the same for every mine piece (the sheet was cut at one scale). The ore house
 * (works-03, MINE_HOUSE_PX roof to base) is drawn as tall as the towns' ordinary houses look on the map
 * (TOWN_HOUSE_WORLD, measured on screen against the ancient town at the same zoom), so the mine reads as part
 * of the same world. Spoil is not a building: heaps are drawn HEAP_SCALE larger, a tip wider than a house.
 */
export const MINE_HOUSE_PX = 150;
export const TOWN_HOUSE_WORLD = 8.8;
export const MINE_WORLD_PER_PX = TOWN_HOUSE_WORLD / MINE_HOUSE_PX;
export const HEAP_SCALE = 1.5;

const sets: Record<keyof typeof MINE_SETS, MillPiece[]> = { works: [], heap: [], detail: [] };

function load(url: string, k: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: img.naturalWidth * MINE_WORLD_PER_PX * k, h: img.naturalHeight * MINE_WORLD_PER_PX * k });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadMinePieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  await Promise.all((Object.keys(MINE_SETS) as (keyof typeof MINE_SETS)[]).map(async (stem) => {
    const got = await Promise.all(Array.from({ length: MINE_SETS[stem] }, (_, k) => load(`${base()}${stem}-${String(k + 1).padStart(2, '0')}.png`, stem === 'heap' ? HEAP_SCALE : 1)));
    sets[stem] = got.filter((p): p is MillPiece => !!p);
  }));
}

/** True when the mine can be drawn: its sprites and the tree library (the sprite pass that draws it) have loaded. */
export const minePiecesReady = () => sets.works.length > 0 && sets.heap.length > 0 && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type MineSpot = { piece: MillPiece; dx: number; dy: number };

const pick = (list: MillPiece[], tile: number, k: number, salt: number) => list[Math.floor(rnd(tile, k, salt) * list.length) % list.length];

/**
 * A mine hex's pieces, stable per tile: the working a little above the centre (stepped `shift` sideways away
 * from a city banner), two or three spoil heaps tipped downhill below and beside it (Deep Mine always shows
 * all three), and two details round it. They sit loose on the hill, with no ground patch, so the hillside
 * itself carries the mine. Upgraded layouts strictly contain every spot of the plain layout in the same place.
 */
export function mineLayout(tile: number, shift = 0, upgraded = false): MineSpot[] {
  if (!minePiecesReady()) return [];
  const flip = rnd(tile, 9, 400) < 0.5 ? -1 : 1;
  const out: MineSpot[] = [{ piece: pick(sets.works, tile, 0, 401), dx: shift - flip * HEX_SIZE * 0.05, dy: -HEX_SIZE * 0.08 }];
  // Base two spoil heaps sit at fixed outer angles; the optional third (always shown on Deep Mine) fills the middle
  // so upgrading keeps every plain piece in place and adds at most one heap.
  const heapAngles = [0.25, 0.75, 0.5];
  const heaps = upgraded || rnd(tile, 1, 402) < 0.5 ? 3 : 2;
  for (let k = 0; k < heaps; k++) {
    const a = Math.PI * heapAngles[k] + (rnd(tile, k, 403) - 0.5) * 0.35;
    const r = HEX_SIZE * (0.3 + rnd(tile, k, 404) * 0.14);
    out.push({ piece: pick(sets.heap, tile, k, 405), dx: shift + flip * Math.cos(a) * r * 1.2, dy: Math.sin(a) * r * 0.7 });
  }
  if (sets.detail.length) {
    for (let k = 0; k < 2; k++) {
      const a = Math.PI * (1.1 + 0.8 * k) + (rnd(tile, k, 406) - 0.5) * 0.5;
      const r = HEX_SIZE * (0.32 + rnd(tile, k, 407) * 0.1);
      out.push({ piece: pick(sets.detail, tile, k, 408), dx: shift - flip * Math.cos(a) * r * 1.2, dy: Math.sin(a) * r * 0.7 + HEX_SIZE * 0.1 });
    }
  }
  return out;
}
