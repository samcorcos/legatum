// The terrain look: organic S2 is the default (decided 2026-10-11). Forests are drawn by connected region from the painted
// tree library (forest.ts), hills and mountains as shaded relief (relief.ts), so a wood reads as one forest and a range as
// one range. One switch stays in the URL for comparing looks (not remembered: reloading without it is the shipped look):
//
//   ?terrain=current   the old drawn circles, triangles and arcs
//
// The retired round 1 and 2 directions (A, B, A-light, S1, S3) are recorded in docs/design/terrain-art/README.md. The
// old one-sprite-per-hex S2 art (public/terrain/forests, hills, mountains and far, with `?organic=0`) was deleted on
// 2026-12-20; an old `?organic=0` link now shows the default look.
import { K } from './grid';
import { untilStalled } from './artWait';
import { loadGroundArt } from './groundTerrain';
import { loadTerrainLibrary, treesReady } from './forest';
import { loadMillPieces } from './millPieces';
import { loadMinePieces } from './minePieces';
import { loadQuarryPieces } from './quarryPieces';
import { loadPasturePieces } from './pasturePieces';
import { loadSaltpetrePieces } from './saltpetrePieces';
import { loadOilPieces } from './oilPieces';
import { loadQuartzPieces } from './quartzPieces';

export const TERRAIN_VARIANTS = ['current', 's2'] as const;
export type TerrainVariant = (typeof TERRAIN_VARIANTS)[number];

const params = new URLSearchParams(globalThis.location?.search ?? '');
const parse = (v: string | null | undefined): TerrainVariant | null => (TERRAIN_VARIANTS as readonly string[]).includes(v ?? '') ? (v as TerrainVariant) : null;
let active: TerrainVariant = parse(params.get('terrain')) ?? 's2';
export const getTerrainVariant = (): TerrainVariant => active;
export function setTerrainVariant(v: TerrainVariant) { active = v; }

// Region-based terrain (organicTerrain.ts): on unless the old look is chosen, and only once the tree library has loaded,
// so the map never shows covered forest hexes with no trees (the drawn glyphs stand in instead).
let treesLoaded = false;
/** The organic look is active: not the old look, and the painted trees have loaded. */
export const isOrganic = (): boolean => active !== 'current' && treesLoaded;

/** Sprite square side, in mockup units (hex radius 27): the organic plan's footprint unit. */
const SIDE = 58;
/** Far plan square side, mockup units. */
const FAR_SIDE = 34;

let spritesReady: Promise<void> | null = null;
/** The terrain art, loaded once: the title screen shows without it, every screen that paints terrain waits for it. */
export function terrainSpritesReady(): Promise<void> {
  return (spritesReady ??= loadTerrainSprites().catch(() => undefined));
}

/** Load the terrain art; await it before the first map draw. */
async function loadTerrainSprites(): Promise<void> {
  await untilStalled(Promise.all([loadGroundArt(), loadTerrainLibrary(), loadMillPieces(), loadMinePieces(), loadQuarryPieces(), loadPasturePieces(), loadSaltpetrePieces(), loadOilPieces(), loadQuartzPieces()]));
  // Decided once: trees that arrive later must not change the look of chunks already drawn.
  treesLoaded = treesReady();
}

/** Organic plan side, mockup units: the classic sprite side (SIDE) near, the far mark side (FAR_SIDE) zoomed out. */
export const organicSide = (far: boolean) => (far ? FAR_SIDE : SIDE) * K;

