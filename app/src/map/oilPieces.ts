// An Oil Well drawn into its land: one compact Machine-Age 4-leg derrick as the anchor piece (no winding wheel,
// capped under 2x town house height), one low storage tank or pump shack (below house height), and two low
// oil-field details (walking-beam pumpjack, drums, valved pipe, or cable spool) scattered loose with no ground patch.
import { counted } from './artWait';
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';
import { TOWN_HOUSE_WORLD } from './minePieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/oil/`;
export const OIL_SETS = { rig: 4, tank: 4, detail: 4 } as const;

/**
 * World units per sprite pixel, anchored to the pump shack (tank-03, OIL_HOUSE_PX roof to base). Derricks stay
 * compact (~1.5x TOWN_HOUSE_WORLD, well under Fable's 2x cap) so they never compete with cities or wonders,
 * while storage tanks/shacks (TANK_SCALE) and oil-field details (DETAIL_SCALE) stay below house height.
 */
export const OIL_HOUSE_PX = 152;
export const OIL_WORLD_PER_PX = TOWN_HOUSE_WORLD / OIL_HOUSE_PX;
export const RIG_SCALE = 1.0;
export const TANK_SCALE = 0.85;
export const DETAIL_SCALE = 0.78;

const SCALE: Record<keyof typeof OIL_SETS, number> = {
  rig: RIG_SCALE,
  tank: TANK_SCALE,
  detail: DETAIL_SCALE,
};

const sets: Record<keyof typeof OIL_SETS, MillPiece[]> = { rig: [], tank: [], detail: [] };

function load(url: string, k: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: img.naturalWidth * OIL_WORLD_PER_PX * k, h: img.naturalHeight * OIL_WORLD_PER_PX * k });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadOilPieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  await Promise.all((Object.keys(OIL_SETS) as (keyof typeof OIL_SETS)[]).map(async (stem) => {
    const got = await Promise.all(Array.from({ length: OIL_SETS[stem] }, (_, k) => load(`${base()}${stem}-${String(k + 1).padStart(2, '0')}.png`, SCALE[stem])));
    sets[stem] = got.filter((p): p is MillPiece => !!p);
  }));
}

/** True when the oil well can be drawn: derricks, tanks/shacks, details and tree library have loaded. */
export const oilPiecesReady = () => sets.rig.length > 0 && sets.tank.length > 0 && sets.detail.length > 0 && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type OilSpot = { piece: MillPiece; dx: number; dy: number };

const pick = (list: MillPiece[], tile: number, k: number, salt: number) => list[Math.floor(rnd(tile, k, salt) * list.length) % list.length];

/**
 * An oil well hex's pieces, stable per tile: one compact derrick as the anchor piece (stepped `shift` sideways
 * away from a city banner), one low storage tank or pump shack to one flank, and two low oil-field details
 * (including the walking-beam pumpjack as a low detail, never as an alternate anchor). No ground patch.
 */
export function oilLayout(tile: number, shift = 0): OilSpot[] {
  if (!oilPiecesReady()) return [];
  const flip = rnd(tile, 9, 600) < 0.5 ? -1 : 1;
  // Anchor: one compact tapered 4-leg derrick slightly above centre.
  const out: OilSpot[] = [{ piece: pick(sets.rig, tile, 0, 601), dx: shift - flip * HEX_SIZE * 0.08, dy: HEX_SIZE * 0.02 }];
  // One low storage tank or pump shack (below house height) to one flank.
  const ta = Math.PI * (0.16 + rnd(tile, 1, 602) * 0.22);
  const tr = HEX_SIZE * (0.33 + rnd(tile, 1, 603) * 0.08);
  out.push({ piece: pick(sets.tank, tile, 0, 604), dx: shift + flip * Math.cos(ta) * tr * 1.12, dy: Math.sin(ta) * tr * 0.65 + HEX_SIZE * 0.06 });
  // Two distinct low details (pumpjack, drums, valved pipeline, or cable spool).
  const firstIdx = Math.floor(rnd(tile, 2, 605) * sets.detail.length) % sets.detail.length;
  const secondIdx = (firstIdx + 1 + Math.floor(rnd(tile, 3, 606) * Math.max(1, sets.detail.length - 1))) % sets.detail.length;
  const dAngles = [0.7, 1.18];
  [firstIdx, secondIdx].forEach((idx, k) => {
    const a = Math.PI * dAngles[k] + (rnd(tile, k, 607) - 0.5) * 0.28;
    const r = HEX_SIZE * (0.32 + rnd(tile, k, 608) * 0.09);
    out.push({ piece: sets.detail[idx], dx: shift + flip * Math.cos(a) * r * 1.12, dy: Math.sin(a) * r * 0.66 + HEX_SIZE * 0.08 });
  });
  return out;
}
