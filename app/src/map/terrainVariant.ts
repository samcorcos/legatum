// Loads the painted ground, trees and works the 3D map uses: its open ground, and what stands in while a model is missing.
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

let treesLoaded = false;
/** Whether the painted trees loaded in time, so works can stand among them as loose pieces instead of discs. */
export const isOrganic = (): boolean => treesLoaded;

let spritesReady: Promise<void> | null = null;
/** The terrain art, loaded once: the title screen shows without it, a game on the 3D map waits for it. */
export function terrainSpritesReady(): Promise<void> {
  return (spritesReady ??= loadTerrainSprites().catch(() => undefined));
}

/** Load the terrain art; await it before the first map draw. */
async function loadTerrainSprites(): Promise<void> {
  await untilStalled(Promise.all([loadGroundArt(), loadTerrainLibrary(), loadMillPieces(), loadMinePieces(), loadQuarryPieces(), loadPasturePieces(), loadSaltpetrePieces(), loadOilPieces(), loadQuartzPieces()]));
  // Decided once: trees that arrive later must not change a map already drawn.
  treesLoaded = treesReady();
}

