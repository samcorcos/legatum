// Painted surfaces for open ground (Grassland, Plains, Desert).
import { counted } from './artWait';
import { rnd } from './noise';

export type GroundKind = 'Grassland' | 'Plains' | 'Desert';
export const GROUND_KINDS: GroundKind[] = ['Grassland', 'Plains', 'Desert'];
export type WaterKind = 'Coast' | 'Ocean';
export const WATER_KINDS: WaterKind[] = ['Coast', 'Ocean'];
export type LazyTerrainKind = WaterKind | 'Tundra';
export type GroundTextureKind = GroundKind | 'Tundra';
export type ImprovementGroundKind = 'farm' | 'irrigated-farm' | 'pasture';
export const IMPROVEMENT_GROUND_KINDS: ImprovementGroundKind[] = ['farm', 'irrigated-farm', 'pasture'];
const root = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/ground/`;
const images = new Map<string, HTMLImageElement>();

export interface GroundFeature { x: number; y: number; size: number; image: 'tree' | 'dune' }

/** A single off-centre accent on roughly one tile in ten, separated from its neighbours. */
export function groundFeature(kind: GroundKind, c: number, r: number): GroundFeature | null {
  const salt = 901 + GROUND_KINDS.indexOf(kind);
  const score = rnd(c, r, salt);
  if (score >= 0.2) return null;
  const near = r & 1
    ? [[1, 0], [1, 1], [0, 1], [-1, 0], [0, -1], [1, -1]]
    : [[1, 0], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1]];
  if (near.some(([dc, dr]) => rnd(c + dc, r + dr, salt) < score)) return null;
  const angle = rnd(c, r, 902) * Math.PI * 2;
  const radius = 15 + rnd(c, r, 903) * 4;
  return {
    x: Math.cos(angle) * radius,
    y: Math.sin(angle) * radius,
    size: kind === 'Desert' ? 29 : 27,
    image: kind === 'Desert' ? 'dune' : 'tree',
  };
}

function load(url: string): Promise<HTMLImageElement> {
  return counted(new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`ground art failed: ${url}`));
    img.src = url;
  }));
}

/** Called beside the feature sprite loader, before the first map draw. Water and tundra load on demand. */
export async function loadGroundArt(): Promise<void> {
  const jobs: Promise<void>[] = [];
  for (const kind of GROUND_KINDS) {
    const dir = kind.toLowerCase();
    // WebP copies of the painted PNGs: a twelfth of the bytes, the same picture at map scale.
    const file = kind === 'Plains' ? 'texture-1024.webp' : 'texture-variety-1024.webp';
    jobs.push(load(`${root()}${dir}/${file}`).then((img) => { images.set(`${kind}:texture`, img); }));
  }
  for (const kind of IMPROVEMENT_GROUND_KINDS) {
    jobs.push(load(`${root()}improvements/${kind}-512.webp`).then((img) => { images.set(`imp:${kind}`, img); }));
  }
  for (const [name, url] of [
    ['tree', 'plains/256/tree-no-patch.png'],
    ['dune', 'desert/256/desert-1.png'],
  ]) jobs.push(load(`${root()}${url}`).then((img) => { images.set(name, img); }));
  await Promise.allSettled(jobs);
}

const terrainRequests = new Map<LazyTerrainKind, 'loading' | 'settled'>();
const terrainSettled: string[] = [];
const terrainListeners = new Set<() => void>();

export function terrainArtEpoch(): number { return terrainSettled.length; }
export function terrainArtSettlements(since: number): string[] { return terrainSettled.slice(since); }
export function onTerrainArtLoad(cb: () => void): () => void {
  terrainListeners.add(cb);
  return () => { terrainListeners.delete(cb); };
}

// The map and backdrop already subscribe to redraw for asset arrivals.
export const onWaterArtLoad = onTerrainArtLoad;

export function terrainTextureKey(kind: LazyTerrainKind): string { return `terrain:${kind}`; }
export function terrainTexturePending(kind: LazyTerrainKind): boolean { return terrainRequests.get(kind) === 'loading'; }

/**
 * Returns a decoded texture, or starts a one-time lazy WebP fetch and leaves the fallback in place.
 */
export function requestTerrainTexture(kind: LazyTerrainKind): HTMLImageElement | undefined {
  const key = terrainTextureKey(kind);
  const existing = images.get(key);
  if (existing) return existing;
  if (terrainRequests.has(kind) || typeof Image === 'undefined') return undefined;
  terrainRequests.set(kind, 'loading');
  load(`${root()}${kind.toLowerCase()}/texture-1024.webp`)
    .then((img) => { images.set(key, img); }, () => { /* keep the existing biome surface */ })
    .finally(() => {
      // A missing image must not keep this chunk waiting on other textures that did arrive.
      terrainRequests.set(kind, 'settled');
      terrainSettled.push(key);
      for (const cb of terrainListeners) cb();
    });
  return undefined;
}

export function groundTexture(kind: GroundKind): HTMLImageElement | undefined { return images.get(`${kind}:texture`); }
/** A biome's painted ground, once it has loaded. */
export function openGround(kind: GroundTextureKind): HTMLImageElement | undefined { return kind === 'Tundra' ? requestTerrainTexture(kind) : groundTexture(kind); }
export function waterTexture(kind: WaterKind): HTMLImageElement | undefined { return images.get(terrainTextureKey(kind)); }
export function improvementGroundTexture(kind: ImprovementGroundKind): HTMLImageElement | undefined { return images.get(`imp:${kind}`); }

/** Context is translated to the tile centre and scaled to radius-27 coordinates. */
export function drawGroundFeature(
  g: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  kind: GroundKind, c: number, r: number, alpha: number,
): boolean {
  // Without its painted texture the tile is plain biome colour, so it keeps the pen-mark fallback.
  if (!groundTexture(kind)) return false;
  const feature = groundFeature(kind, c, r);
  if (!feature) return true;
  const image = images.get(feature.image);
  if (!image) return false;
  g.save();
  g.globalAlpha *= alpha * 0.72;
  g.imageSmoothingEnabled = true;
  g.imageSmoothingQuality = 'high';
  g.drawImage(image, feature.x - feature.size / 2, feature.y - feature.size / 2, feature.size, feature.size);
  g.restore();
  return true;
}
