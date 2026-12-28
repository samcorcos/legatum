// A Pasture drawn into its meadow: one weathered timber/wattle paddock pen as the anchor piece, paired with low
// all-era details (loose hayricks, water trough, haycocks, feed crib) and — on roughly half of pasture hexes —
// one small rural shelter at quieter-than-town scale (terrain/library/pasture, cut by tools/art/mill_assets.py).
import { counted } from './artWait';
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';
import { TOWN_HOUSE_WORLD } from './minePieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/pasture/`;
export const PASTURE_SETS = { pen: 4, shelter: 4, detail: 4 } as const;

/**
 * World units per sprite pixel, anchored to the pasture shelters (shelter-03, PASTURE_SHELTER_PX roof to base).
 * Pastures stay quieter than Mines and Quarries: the fence pen is the largest anchor piece (PEN_SCALE), while
 * shelters (SHELTER_SCALE) are kept modest — smaller than a town house — and details stay low (DETAIL_SCALE).
 */
export const PASTURE_SHELTER_PX = 152;
export const PASTURE_WORLD_PER_PX = TOWN_HOUSE_WORLD / PASTURE_SHELTER_PX;
export const PEN_SCALE = 1.45;
export const SHELTER_SCALE = 0.72;
export const DETAIL_SCALE = 0.78;

const SCALE: Record<keyof typeof PASTURE_SETS, number> = {
  pen: PEN_SCALE,
  shelter: SHELTER_SCALE,
  detail: DETAIL_SCALE,
};

const sets: Record<keyof typeof PASTURE_SETS, MillPiece[]> = { pen: [], shelter: [], detail: [] };

function load(url: string, k: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: img.naturalWidth * PASTURE_WORLD_PER_PX * k, h: img.naturalHeight * PASTURE_WORLD_PER_PX * k });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadPasturePieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  await Promise.all((Object.keys(PASTURE_SETS) as (keyof typeof PASTURE_SETS)[]).map(async (stem) => {
    const got = await Promise.all(Array.from({ length: PASTURE_SETS[stem] }, (_, k) => load(`${base()}${stem}-${String(k + 1).padStart(2, '0')}.png`, SCALE[stem])));
    sets[stem] = got.filter((p): p is MillPiece => !!p);
  }));
}

/** True when the pasture can be drawn: pens, details and the tree library (plus a shelter for Ranch) have loaded. */
export const pasturePiecesReady = (upgraded = false) =>
  sets.pen.length > 0 && sets.detail.length > 0 && (!upgraded || sets.shelter.length > 0) && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type PastureSpot = { piece: MillPiece; dx: number; dy: number };

const pick = (list: MillPiece[], tile: number, k: number, salt: number) => list[Math.floor(rnd(tile, k, salt) * list.length) % list.length];

/**
 * A pasture hex's pieces, stable per tile: one fence pen as the anchor piece (stepped `shift` sideways away from
 * a city banner), plus either one small shelter + one detail (roughly half of pasture hexes) or two low details
 * (the other half, keeping pastures quiet and open over their painted meadow wash). A Ranch (`upgraded`) keeps
 * every piece the plain Pasture shows in the same place and ensures the small shelter is always present (still
 * at most one building per hex).
 */
export function pastureLayout(tile: number, shift = 0, upgraded = false): PastureSpot[] {
  if (!pasturePiecesReady(upgraded)) return [];
  const flip = rnd(tile, 9, 500) < 0.5 ? -1 : 1;
  // Anchor piece: the fenced paddock pen near centre, slightly below the Cattle medallion.
  const out: PastureSpot[] = [{ piece: pick(sets.pen, tile, 0, 501), dx: shift - flip * HEX_SIZE * 0.06, dy: HEX_SIZE * 0.06 }];
  const withShelter = sets.shelter.length > 0 && rnd(tile, 4, 502) < 0.5;
  // Secondary piece off to one flank: a small shelter on roughly half of hexes, otherwise a first detail.
  const a1 = Math.PI * (0.18 + rnd(tile, 1, 503) * 0.25);
  const r1 = HEX_SIZE * (0.34 + rnd(tile, 1, 504) * 0.08);
  const firstSecondary = withShelter ? pick(sets.shelter, tile, 0, 505) : pick(sets.detail, tile, 0, 506);
  out.push({ piece: firstSecondary, dx: shift + flip * Math.cos(a1) * r1 * 1.12, dy: Math.sin(a1) * r1 * 0.65 + HEX_SIZE * 0.04 });
  // One low detail on the opposite flank (distinct index when two details are placed).
  const a2 = Math.PI * (0.72 + rnd(tile, 2, 507) * 0.24);
  const r2 = HEX_SIZE * (0.33 + rnd(tile, 2, 508) * 0.08);
  const dIdx = (Math.floor(rnd(tile, 0, 506) * sets.detail.length) + 1 + Math.floor(rnd(tile, 2, 509) * Math.max(1, sets.detail.length - 1))) % sets.detail.length;
  const secondDetail = withShelter ? pick(sets.detail, tile, 1, 510) : sets.detail[dIdx];
  out.push({ piece: secondDetail, dx: shift + flip * Math.cos(a2) * r2 * 1.12, dy: Math.sin(a2) * r2 * 0.65 + HEX_SIZE * 0.08 });
  // Ranch always shows the small shelter; if the plain Pasture had no shelter, append it without moving existing pieces.
  if (upgraded && !withShelter && sets.shelter.length > 0) {
    const a3 = Math.PI * (1.28 + rnd(tile, 3, 511) * 0.28);
    const r3 = HEX_SIZE * (0.31 + rnd(tile, 3, 512) * 0.07);
    out.push({ piece: pick(sets.shelter, tile, 0, 505), dx: shift - flip * Math.cos(a3) * r3 * 1.12, dy: Math.sin(a3) * r3 * 0.62 + HEX_SIZE * 0.04 });
  }
  return out;
}
