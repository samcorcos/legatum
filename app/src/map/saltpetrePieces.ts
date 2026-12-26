// A Saltpetre Works drawn into its land: one sheltered nitre bed as the anchor piece, one modest Renaissance boiling
// house with a short brick flue at town world scale, and two low details (leaching vats with crystalline crust,
// stave tubs, casks, or firewood/barrow) scattered loose with no ground patch (terrain/library/saltpetre).
import { counted } from './artWait';
import { HEX_SIZE } from './grid';
import { rnd } from './noise';
import { treesReady } from './forest';
import type { MillPiece } from './millPieces';
import { TOWN_HOUSE_WORLD } from './minePieces';

const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/saltpetre/`;
export const SALTPETRE_SETS = { bed: 4, shed: 4, detail: 4 } as const;

/**
 * World units per sprite pixel, anchored to the boiling house (shed-01, SALTPETRE_HOUSE_PX roof to base) matching
 * TOWN_HOUSE_WORLD so every Saltpetre Works reads as a modest working site. The long nitre bed is scaled slightly
 * larger (BED_SCALE) as the unmistakable anchor piece, and leaching/cask details stay low (DETAIL_SCALE).
 */
export const SALTPETRE_HOUSE_PX = 155;
export const SALTPETRE_WORLD_PER_PX = TOWN_HOUSE_WORLD / SALTPETRE_HOUSE_PX;
export const BED_SCALE = 1.25;
export const DETAIL_SCALE = 0.85;

const SCALE: Record<keyof typeof SALTPETRE_SETS, number> = {
  bed: BED_SCALE,
  shed: 1,
  detail: DETAIL_SCALE,
};

const sets: Record<keyof typeof SALTPETRE_SETS, MillPiece[]> = { bed: [], shed: [], detail: [] };

function load(url: string, k: number): Promise<MillPiece | null> {
  return counted(new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ img, w: img.naturalWidth * SALTPETRE_WORLD_PER_PX * k, h: img.naturalHeight * SALTPETRE_WORLD_PER_PX * k });
    img.onerror = () => resolve(null);
    img.src = url;
  }));
}

/** Called beside the tree library, before the first map draw. */
export async function loadSaltpetrePieces(): Promise<void> {
  if (typeof Image === 'undefined') return;
  await Promise.all((Object.keys(SALTPETRE_SETS) as (keyof typeof SALTPETRE_SETS)[]).map(async (stem) => {
    const got = await Promise.all(Array.from({ length: SALTPETRE_SETS[stem] }, (_, k) => load(`${base()}${stem}-${String(k + 1).padStart(2, '0')}.png`, SCALE[stem])));
    sets[stem] = got.filter((p): p is MillPiece => !!p);
  }));
}

/** True when the saltpetre works can be drawn: nitre beds, boiling sheds, details and tree library have loaded. */
export const saltpetrePiecesReady = () => sets.bed.length > 0 && sets.shed.length > 0 && sets.detail.length > 0 && treesReady();

/** A placed piece: its sprite and its foot in world offsets from the hex centre. */
export type SaltpetreSpot = { piece: MillPiece; dx: number; dy: number };

const pick = (list: MillPiece[], tile: number, k: number, salt: number) => list[Math.floor(rnd(tile, k, salt) * list.length) % list.length];

/**
 * A saltpetre hex's pieces, stable per tile: one long sheltered nitre bed as the anchor piece (stepped `shift`
 * sideways away from a city banner), one boiling house with brick flue on every hex, and two low leaching/cask
 * details fanning out below. No ground patch; sits cleanly on Plains, Desert, and Grassland.
 */
export function saltpetreLayout(tile: number, shift = 0): SaltpetreSpot[] {
  if (!saltpetrePiecesReady()) return [];
  const flip = rnd(tile, 9, 550) < 0.5 ? -1 : 1;
  // Anchor: long sheltered nitre bed slightly above centre.
  const out: SaltpetreSpot[] = [{ piece: pick(sets.bed, tile, 0, 551), dx: shift - flip * HEX_SIZE * 0.08, dy: -HEX_SIZE * 0.04 }];
  // Single boiling house with brick flue on every hex, offset to one flank.
  const sa = Math.PI * (0.16 + rnd(tile, 1, 552) * 0.2);
  const sr = HEX_SIZE * (0.33 + rnd(tile, 1, 553) * 0.08);
  out.push({ piece: pick(sets.shed, tile, 0, 554), dx: shift + flip * Math.cos(sa) * sr * 1.12, dy: Math.sin(sa) * sr * 0.65 + HEX_SIZE * 0.04 });
  // Two distinct details (preferring a leaching vat/tub in the first slot so the crystalline crust reads clearly).
  const firstIdx = Math.floor(rnd(tile, 2, 555) * 2) % sets.detail.length;
  const secondIdx = (2 + Math.floor(rnd(tile, 3, 556) * Math.max(1, sets.detail.length - 2))) % sets.detail.length;
  const dAngles = [0.68, 1.15];
  [firstIdx, secondIdx].forEach((idx, k) => {
    const a = Math.PI * dAngles[k] + (rnd(tile, k, 557) - 0.5) * 0.28;
    const r = HEX_SIZE * (0.32 + rnd(tile, k, 558) * 0.09);
    out.push({ piece: sets.detail[idx], dx: shift + flip * Math.cos(a) * r * 1.12, dy: Math.sin(a) * r * 0.66 + HEX_SIZE * 0.08 });
  });
  return out;
}
