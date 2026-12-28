// A Quarry drawn into its land: a stepped limestone cut face, stacked dressed blocks, and one modest working or detail
// (a mason's shed, A-frame hoist, loaded stone sledge, or timber rollers/rubble) scattered loose on the terrain,
// painted like the town art (terrain/library/quarry, cut by tools/art/mill_assets.py at one scale for the whole sheet).
import { counted } from './artWait';
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';
import { TOWN_HOUSE_WORLD } from './minePieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/quarry/`;
export const QUARRY_SETS = { cut: 4, block: 4, work: 4 } as const;

/**
 * World units per sprite pixel, the same for every quarry piece (the sheet was cut at one scale). The mason's shed
 * (work-01, QUARRY_HOUSE_PX roof to base) is drawn as tall as the towns' ordinary houses look on the map
 * (TOWN_HOUSE_WORLD), so the quarry reads as a modest working site at town scale and never as a landmark.
 * Stepped cut faces are scaled by CUT_SCALE so the quarry bench reads as terrain relief rather than a tiny boulder.
 */
export const QUARRY_HOUSE_PX = 142;
export const QUARRY_WORLD_PER_PX = TOWN_HOUSE_WORLD / QUARRY_HOUSE_PX;
export const CUT_SCALE = 1.35;

const sets: Record<keyof typeof QUARRY_SETS, MillPiece[]> = { cut: [], block: [], work: [] };

function load(url: string, k: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: img.naturalWidth * QUARRY_WORLD_PER_PX * k, h: img.naturalHeight * QUARRY_WORLD_PER_PX * k });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadQuarryPieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  await Promise.all((Object.keys(QUARRY_SETS) as (keyof typeof QUARRY_SETS)[]).map(async (stem) => {
    const got = await Promise.all(Array.from({ length: QUARRY_SETS[stem] }, (_, k) => load(`${base()}${stem}-${String(k + 1).padStart(2, '0')}.png`, stem === 'cut' ? CUT_SCALE : 1)));
    sets[stem] = got.filter((p): p is MillPiece => !!p);
  }));
}

/** True when the quarry can be drawn: its sprites and the tree library (the sprite pass that draws it) have loaded. */
export const quarryPiecesReady = () => sets.cut.length > 0 && sets.block.length > 0 && sets.work.length > 0 && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type QuarrySpot = { piece: MillPiece; dx: number; dy: number };

const pick = (list: MillPiece[], tile: number, k: number, salt: number) => list[Math.floor(rnd(tile, k, salt) * list.length) % list.length];

/**
 * A quarry hex's pieces, stable per tile: one stepped cut face a little above the centre (stepped `shift` sideways
 * away from a city banner), two stacks of dressed stone blocks below and beside it, and one modest working/detail
 * (at most one building at town scale) off to the opposite side. Deep Quarry (`upgraded`) keeps every plain piece
 * in the same place and adds a third block stack.
 */
export function quarryLayout(tile: number, shift = 0, upgraded = false): QuarrySpot[] {
  if (!quarryPiecesReady()) return [];
  const flip = rnd(tile, 9, 450) < 0.5 ? -1 : 1;
  // Stepped rock-cut face sits slightly above centre so blocks and workings fan out below it in painter order.
  const out: QuarrySpot[] = [{ piece: pick(sets.cut, tile, 0, 451), dx: shift - flip * HEX_SIZE * 0.08, dy: -HEX_SIZE * 0.06 }];
  // Two stacks of dressed stone blocks below the cut face.
  for (let k = 0; k < 2; k++) {
    const a = Math.PI * (0.22 + 0.52 * k) + (rnd(tile, k, 453) - 0.5) * 0.35;
    const r = HEX_SIZE * (0.31 + rnd(tile, k, 454) * 0.11);
    out.push({ piece: pick(sets.block, tile, k, 455), dx: shift + flip * Math.cos(a) * r * 1.15, dy: Math.sin(a) * r * 0.68 + HEX_SIZE * 0.04 });
  }
  // One modest working or detail (mason's shed, A-frame hoist, stone sledge, or rollers/rubble) on the opposite flank.
  const wa = Math.PI * (1.25 + rnd(tile, 2, 456) * 0.45);
  const wr = HEX_SIZE * (0.32 + rnd(tile, 3, 457) * 0.09);
  out.push({ piece: pick(sets.work, tile, 0, 458), dx: shift - flip * Math.cos(wa) * wr * 1.15, dy: Math.sin(wa) * wr * 0.65 + HEX_SIZE * 0.08 });
  // Deep Quarry adds a third block stack between the two base stacks without moving any plain piece.
  if (upgraded) {
    const a = Math.PI * 0.48 + (rnd(tile, 4, 459) - 0.5) * 0.25;
    const r = HEX_SIZE * (0.36 + rnd(tile, 4, 460) * 0.08);
    out.push({ piece: pick(sets.block, tile, 2, 461), dx: shift + flip * Math.cos(a) * r * 1.15, dy: Math.sin(a) * r * 0.68 + HEX_SIZE * 0.06 });
  }
  return out;
}
