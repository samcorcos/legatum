// A Quartz Mine drawn into its land: one present-day industrial warm-buff silica stockpile with an inclined steel
// conveyor as the anchor piece, one muted concrete/slate crusher shed or twin-silo building (town house scale),
// and two low industrial details (screening hopper, bulk silica sacks, freestanding conveyor, or low gravel bench)
// scattered loose with no ground patch across both Desert and Hills.
import { counted } from './artWait';
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';
import { TOWN_HOUSE_WORLD } from './minePieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/quartz/`;
export const QUARTZ_SETS = { heap: 4, shed: 4, detail: 4 } as const;

/**
 * World units per sprite pixel, anchored to the industrial sheds/silos (QUARTZ_HOUSE_PX roof to base).
 * Crusher sheds and twin silos sit at town-house scale (SHED_SCALE), stockpile-and-conveyor anchors read
 * clearly beside them (HEAP_SCALE), and secondary details stay compact below house height (DETAIL_SCALE).
 */
export const QUARTZ_HOUSE_PX = 166;
export const QUARTZ_WORLD_PER_PX = TOWN_HOUSE_WORLD / QUARTZ_HOUSE_PX;
export const HEAP_SCALE = 0.96;
export const SHED_SCALE = 0.94;
export const DETAIL_SCALE = 0.78;

const SCALE: Record<keyof typeof QUARTZ_SETS, number> = {
  heap: HEAP_SCALE,
  shed: SHED_SCALE,
  detail: DETAIL_SCALE,
};

const sets: Record<keyof typeof QUARTZ_SETS, MillPiece[]> = { heap: [], shed: [], detail: [] };

function load(url: string, k: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: img.naturalWidth * QUARTZ_WORLD_PER_PX * k, h: img.naturalHeight * QUARTZ_WORLD_PER_PX * k });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadQuartzPieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  await Promise.all((Object.keys(QUARTZ_SETS) as (keyof typeof QUARTZ_SETS)[]).map(async (stem) => {
    const got = await Promise.all(Array.from({ length: QUARTZ_SETS[stem] }, (_, k) => load(`${base()}${stem}-${String(k + 1).padStart(2, '0')}.png`, SCALE[stem])));
    sets[stem] = got.filter((p): p is MillPiece => !!p);
  }));
}

/** True when the quartz mine can be drawn: stockpile-and-conveyor anchors, sheds/silos, details and tree library have loaded. */
export const quartzPiecesReady = () => sets.heap.length > 0 && sets.shed.length > 0 && sets.detail.length > 0 && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type QuartzSpot = { piece: MillPiece; dx: number; dy: number };

const pick = (list: MillPiece[], tile: number, k: number, salt: number) => list[Math.floor(rnd(tile, k, salt) * list.length) % list.length];

/**
 * A quartz mine hex's pieces, stable per tile: one conical warm-buff silica stockpile-and-conveyor anchor
 * (stepped `shift` sideways away from a city banner), one concrete/slate crusher shed or twin silo to one flank,
 * and two distinct low industrial details. Terrain-agnostic across Desert and Hills, with no ground patch.
 */
export function quartzLayout(tile: number, shift = 0): QuartzSpot[] {
  if (!quartzPiecesReady()) return [];
  const flip = rnd(tile, 9, 700) < 0.5 ? -1 : 1;
  // Anchor: conical warm-buff silica stockpile fed by an inclined steel conveyor.
  const out: QuartzSpot[] = [{ piece: pick(sets.heap, tile, 0, 701), dx: shift - flip * HEX_SIZE * 0.1, dy: HEX_SIZE * 0.04 }];
  // Single building: one concrete/slate crusher shed, twin silo, screening house, or bagging warehouse.
  const sa = Math.PI * (0.14 + rnd(tile, 1, 702) * 0.22);
  const sr = HEX_SIZE * (0.34 + rnd(tile, 1, 703) * 0.08);
  out.push({ piece: pick(sets.shed, tile, 0, 704), dx: shift + flip * Math.cos(sa) * sr * 1.12, dy: Math.sin(sa) * sr * 0.64 + HEX_SIZE * 0.06 });
  // Two distinct low industrial details (screening hopper, bulk sacks, conveyor section, or low gravel bench).
  const firstIdx = Math.floor(rnd(tile, 2, 705) * sets.detail.length) % sets.detail.length;
  const secondIdx = (firstIdx + 1 + Math.floor(rnd(tile, 3, 706) * Math.max(1, sets.detail.length - 1))) % sets.detail.length;
  const dAngles = [0.72, 1.18];
  [firstIdx, secondIdx].forEach((idx, k) => {
    const a = Math.PI * dAngles[k] + (rnd(tile, k, 707) - 0.5) * 0.26;
    const r = HEX_SIZE * (0.32 + rnd(tile, k, 708) * 0.08);
    out.push({ piece: sets.detail[idx], dx: shift + flip * Math.cos(a) * r * 1.12, dy: Math.sin(a) * r * 0.66 + HEX_SIZE * 0.08 });
  });
  return out;
}
