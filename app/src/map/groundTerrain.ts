// Painted surfaces for open ground (Grassland, Plains, Desert, Tundra), which the 3D map lays on its land.
import { counted } from './artWait';

export type GroundKind = 'Grassland' | 'Plains' | 'Desert';
export const GROUND_KINDS: GroundKind[] = ['Grassland', 'Plains', 'Desert'];
export type GroundTextureKind = GroundKind | 'Tundra';
const root = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/ground/`;
const images = new Map<GroundTextureKind, HTMLImageElement>();

function load(url: string): Promise<HTMLImageElement> {
  return counted(new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`ground art failed: ${url}`));
    img.src = url;
  }));
}

const listeners = new Set<() => void>();
/** Called when one of these pictures has loaded or failed (the map asks for a frame). Returns the unsubscribe. */
export function onGroundArtLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => { listeners.delete(cb); };
}
/** Loads one surface. When the picture fails, the land keeps its plain colour. */
const loadGround = (kind: GroundTextureKind, file: string): Promise<void> => load(`${root()}${kind.toLowerCase()}/${file}`)
  .then((img) => { images.set(kind, img); }, () => undefined)
  .finally(() => { for (const cb of listeners) cb(); });

/** Called beside the tree library, before the 3D map first draws. Tundra loads on demand. */
export async function loadGroundArt(): Promise<void> {
  // WebP copies of the painted PNGs: a twelfth of the bytes, the same picture at map scale.
  await Promise.all(GROUND_KINDS.map((kind) => loadGround(kind, kind === 'Plains' ? 'texture-1024.webp' : 'texture-variety-1024.webp')));
}

let tundraAsked = false;
/** A biome's painted ground, once it has loaded. The first call for Tundra starts its download. */
export function openGround(kind: GroundTextureKind): HTMLImageElement | undefined {
  if (kind === 'Tundra' && !tundraAsked && typeof Image !== 'undefined') {
    tundraAsked = true;
    void loadGround(kind, 'texture-1024.webp');
  }
  return images.get(kind);
}
