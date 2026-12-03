// Forests drawn as stands of painted trees (terrain/library/trees), scattered over the forest land as one
// continuous wood rather than a sprite per hex. Points sit on a jittered world grid, so a forest crosses
// hex edges without seams; the mix of species follows the land around it (pines by tundra and hills, scrub
// by desert) and drifts in slow patches, so a wood reads as stands rather than a shuffled deck.
import type { Terrain } from '../types';
import { HEX_SIZE, centerX, centerY, nearestTile, neighborIndex } from './grid';
import { rnd } from './noise';

type Group = 'conifer' | 'broadleaf' | 'scrub' | 'bare';
const COUNT: Record<Group, number> = { conifer: 12, broadleaf: 12, scrub: 12, bare: 6 };
const GROUPS: Group[] = ['conifer', 'broadleaf', 'scrub', 'bare'];
const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/trees/`;
const small: HTMLImageElement[][] = [];
const large: HTMLImageElement[][] = [];

/** World px between tree points, and a tree's drawn height in world px. */
const STEP = HEX_SIZE * 0.32;
const TREE_H = HEX_SIZE * 0.6;

export interface Tree { x: number; y: number; tile: number; group: number; sprite: number; scale: number; flip: boolean; rank: number }
export interface Forest { trees: Tree[]; byTile: Map<number, number[]> }

export interface ForestInput {
  w: number;
  h: number;
  terrainAt: (i: number) => Terrain | null;
  isCity: (i: number) => boolean;
}

function load(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`tree art failed: ${url}`));
    img.src = url;
  });
}

let rock: HTMLImageElement | null = null;
/** The painted rock surface (terrain/library/rock), laid over the shaded relief as detail. */
export const rockTexture = () => rock;

/** The painted terrain library: tree sprites at two sizes and the rock surface. */
export async function loadTerrainLibrary(): Promise<void> {
  const jobs: Promise<void>[] = [];
  jobs.push(load(`${base()}../rock/rock-512.png`).then((img) => { rock = img; }));
  GROUPS.forEach((g, gi) => {
    small[gi] = [];
    large[gi] = [];
    for (let k = 0; k < COUNT[g]; k++) {
      const name = `${g}-${String(k + 1).padStart(2, '0')}.png`;
      jobs.push(load(`${base()}${name}`).then((img) => { small[gi][k] = img; }));
      jobs.push(load(`${base()}128/${name}`).then((img) => { large[gi][k] = img; }));
    }
  });
  await Promise.allSettled(jobs);
}

export const treesReady = () => small.length === GROUPS.length && small.every((l, gi) => l.filter(Boolean).length === COUNT[GROUPS[gi]]);

/** Smooth value noise on a coarse lattice, 0..1, for slow drifts across a wood. */
function slow(x: number, y: number, cell: number, salt: number): number {
  const fx = x / cell;
  const fy = y / cell;
  const ix = Math.floor(fx);
  const iy = Math.floor(fy);
  const tx = fx - ix;
  const ty = fy - iy;
  const sx = tx * tx * (3 - 2 * tx);
  const sy = ty * ty * (3 - 2 * ty);
  const a = rnd(ix, iy, salt);
  const b = rnd(ix + 1, iy, salt);
  const c = rnd(ix, iy + 1, salt);
  const d = rnd(ix + 1, iy + 1, salt);
  return a + (b - a) * sx + (c - a + (a - b + d - c) * sx) * sy;
}

const OPEN = new Set<Terrain>(['Grassland', 'Plains', 'Desert', 'Tundra']);

/** Species weights (conifer, broadleaf, scrub, bare) for a forest tile, from the land around it. */
function weights(i: number, inp: ForestInput): number[] {
  const near: Terrain[] = [];
  for (let e = 0; e < 6; e++) {
    const j = neighborIndex(i, e, inp.w, inp.h);
    const t = j >= 0 ? inp.terrainAt(j) : null;
    if (t) near.push(t);
  }
  const n = (k: Terrain) => near.filter((t) => t === k).length;
  const wt = [1, 2.2, 0.15, 0.05];
  wt[0] += n('Tundra') * 1.6 + n('Mountains') * 0.8 + n('Hills') * 0.5;
  wt[3] += n('Tundra') * 0.5;
  wt[1] -= n('Tundra') * 0.35;
  wt[2] += n('Desert') * 1.4 + n('Plains') * 0.45;
  wt[1] -= n('Desert') * 0.2;
  return wt.map((v) => Math.max(0.02, v));
}

export function buildForest(inp: ForestInput): Forest {
  const { w, h } = inp;
  const trees: Tree[] = [];
  const wcache = new Map<number, number[]>();
  const R = HEX_SIZE;
  const maxX = centerX(w - 1, w) + R * 1.2;
  const maxY = centerY((h - 1) * w, w) + R;
  const rows = Math.ceil((maxY + R) / STEP);
  const cols = Math.ceil((maxX + R) / STEP);
  for (let gy = 0; gy < rows; gy++) {
    for (let gx = 0; gx < cols; gx++) {
      const x = (gx + 0.5 * (gy & 1) + (rnd(gx, gy, 811) - 0.5) * 0.9) * STEP - R * 0.5;
      const y = (gy + (rnd(gx, gy, 812) - 0.5) * 0.9) * STEP * 0.87 - R * 0.5;
      const i = nearestTile(x, y, w, h);
      const t = inp.terrainAt(i);
      if (!t) continue;
      const dx = x - centerX(i, w);
      const dy = y - centerY(i, w);
      const d = Math.sqrt(dx * dx + dy * dy) / R;
      let home = i;
      let p: number;
      if (t === 'Forest') {
        if (inp.isCity(i) && d < 0.62) continue;
        // Glades: a slow noise thins the wood in places, never to bare ground.
        p = 0.78 + 0.22 * Math.min(1, slow(x, y, R * 1.3, 821) * 1.6);
      } else if (OPEN.has(t) && d > 0.55 && !inp.isCity(i)) {
        // Stragglers: a few trees step out of a wood onto the open land beside it.
        const a = Math.atan2(dy, dx);
        const e = ((Math.round((a / Math.PI) * 3) % 6) + 6) % 6;
        const j = neighborIndex(i, e, w, h);
        if (j < 0 || inp.terrainAt(j) !== 'Forest') continue;
        home = j;
        p = (d - 0.55) * 0.9 * (0.4 + slow(x, y, R * 0.8, 822));
      } else continue;
      if (rnd(gx, gy, 813) > p) continue;
      let wt = wcache.get(home);
      if (!wt) { wt = weights(home, inp); wcache.set(home, wt); }
      // Stands: a slow noise leans each patch towards one species before the per-tree draw.
      const lean = slow(x, y, R * 1.6, 831);
      const tilt = [wt[0] * (0.4 + 1.2 * lean), wt[1] * (1.6 - 1.2 * lean), wt[2], wt[3]];
      const sum = tilt[0] + tilt[1] + tilt[2] + tilt[3];
      let pick = rnd(gx, gy, 814) * sum;
      let group = 0;
      while (group < 3 && pick >= tilt[group]) { pick -= tilt[group]; group++; }
      const sprite = Math.floor(rnd(gx, gy, 815) * COUNT[GROUPS[group]]);
      const scale = (0.82 + 0.36 * rnd(gx, gy, 816)) * (group === 2 ? 0.8 : group === 3 ? 0.95 : 1) * (home === i ? 1 : 0.85);
      trees.push({ x, y, tile: i, group, sprite, scale, flip: rnd(gx, gy, 817) < 0.5, rank: rnd(gx, gy, 818) });
    }
  }
  trees.sort((a, b) => a.y - b.y || a.x - b.x);
  const byTile = new Map<number, number[]>();
  trees.forEach((tr, k) => {
    const l = byTile.get(tr.tile);
    if (l) l.push(k);
    else byTile.set(tr.tile, [k]);
  });
  return { trees, byTile };
}

/** One tree, its trunk foot at (x, y); s is device px per world px. Far views draw half the trees, larger. */
export function drawTree(g: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, tr: Tree, s: number, far: boolean, alpha: number) {
  if (far && tr.rank > 0.5) return;
  const hgt = TREE_H * tr.scale * (far ? 1.25 : 1);
  const img = (hgt * s > 44 ? large : small)[tr.group]?.[tr.sprite] ?? small[tr.group]?.[tr.sprite];
  if (!img) return;
  g.globalAlpha = alpha;
  // The sprites' trunks stand about one texel above the bottom edge.
  const y = tr.y + hgt * 0.02;
  if (tr.flip) {
    g.save();
    g.translate(tr.x, 0);
    g.scale(-1, 1);
    g.drawImage(img, -hgt / 2, y - hgt, hgt, hgt);
    g.restore();
  } else g.drawImage(img, tr.x - hgt / 2, y - hgt, hgt, hgt);
}
