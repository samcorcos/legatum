// Optional painted surfaces for open ground. The URL choice is fixed for the page's lifetime.
import { rnd } from './noise';

export type GroundKind = 'Grassland' | 'Plains' | 'Desert';
export const GROUND_KINDS: GroundKind[] = ['Grassland', 'Plains', 'Desert'];
export const isPaintedGround = new URLSearchParams(globalThis.location?.search ?? '').get('ground') === 'painted';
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
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`ground art failed: ${url}`));
    img.src = url;
  });
}

/** Called beside the feature sprite loader, before the first map draw. */
export async function loadGroundArt(): Promise<void> {
  if (!isPaintedGround) return;
  const jobs: Promise<void>[] = [];
  for (const kind of GROUND_KINDS) {
    const dir = kind.toLowerCase();
    const file = kind === 'Plains' ? 'texture-1024.png' : 'texture-variety-1024.png';
    jobs.push(load(`${root()}${dir}/${file}`).then((img) => { images.set(`${kind}:texture`, img); }));
  }
  for (const [name, url] of [
    ['tree', 'plains/256/tree-no-patch.png'],
    ['dune', 'desert/256/desert-1.png'],
  ]) jobs.push(load(`${root()}${url}`).then((img) => { images.set(name, img); }));
  await Promise.allSettled(jobs);
}

export const groundTexture = (kind: GroundKind): HTMLImageElement | undefined => images.get(`${kind}:texture`);

/** Context is translated to the tile centre and scaled to radius-27 coordinates. */
export function drawGroundFeature(
  g: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  kind: GroundKind, c: number, r: number, alpha: number,
): boolean {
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
