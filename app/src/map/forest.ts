// Forests drawn as stands of painted trees (terrain/library/trees), scattered over the forest land as one
// continuous wood rather than a sprite per hex. Points sit on a jittered world grid, so a forest crosses
// hex edges without seams. Each wood is one forest type chosen by its climate (forestType), and trees are sized
// against the town art (a tree stands about twice a house).
import { counted } from './artWait';
import type { Terrain } from '../types';
import { HEX_SIZE, HEX_W, ROW_H, centerX, centerY, nearestTile, neighborIndex } from './grid';
import { rnd } from './noise';

type Group = 'conifer' | 'broadleaf' | 'scrub' | 'bare';
const COUNT: Record<Group, number> = { conifer: 12, broadleaf: 12, scrub: 12, bare: 6 };
const GROUPS: Group[] = ['conifer', 'broadleaf', 'scrub', 'bare'];
const base = () => `${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? '/'}terrain/library/trees/`;
const small: HTMLImageElement[][] = [];
const large: HTMLImageElement[][] = [];

/** World px between tree points, and a tree's drawn height in world px. */
const STEP = HEX_SIZE * 0.2;
const TREE_H = HEX_SIZE * 0.36;

export interface Tree { x: number; y: number; tile: number; group: number; sprite: number; scale: number; flip: boolean; rank: number }
export interface Forest { trees: Tree[]; byTile: Map<number, number[]> }

export interface ForestInput {
  w: number;
  h: number;
  terrainAt: (i: number) => Terrain | null;
  isCity: (i: number) => boolean;
}

function load(url: string): Promise<HTMLImageElement> {
  return counted(new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`tree art failed: ${url}`));
    img.src = url;
  }));
}

let rock: HTMLImageElement | null = null;
/** The painted rock surface (terrain/library/rock), laid over the shaded relief as detail. */
export const rockTexture = () => rock;

/** The painted terrain library: tree sprites at two sizes and the rock surface. */
export async function loadTerrainLibrary(): Promise<void> {
  const jobs: Promise<void>[] = [];
  jobs.push(load(`${base()}../rock/rock-512.webp`).then((img) => { rock = img; }));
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

/**
 * Real woods are mostly one kind of tree: a forest type is a short list of similar species (group, sprite), and
 * each place takes the type its climate suggests, read from the land within two hexes: spruce and fir by
 * tundra and high ground, pine on the hill margins, oak and beech in the temperate lowlands, cypress, stone pine
 * and olive where it turns dry, and scrub woodland by the desert.
 */
const C = 0, B = 1, SC = 2, BA = 3;
const TYPES: [number, number][][] = [
  /* boreal */ [[C, 0], [C, 2], [C, 5], [C, 7], [C, 9], [C, 11]],
  /* pine */ [[C, 1], [C, 8], [C, 10]],
  /* temperate */ [[B, 0], [B, 1], [B, 2], [B, 3], [B, 4], [B, 5], [B, 6], [B, 7], [B, 9], [B, 10], [B, 11]],
  /* dry Mediterranean */ [[C, 3], [C, 4], [SC, 0], [SC, 1], [SC, 2]],
  /* scrub woodland */ [[SC, 3], [SC, 4], [SC, 5], [SC, 6], [SC, 7], [SC, 8], [SC, 9], [SC, 10], [SC, 11], [BA, 2]],
];
/** The type a wood shades into at its fringe, as an occasional accent. */
const ACCENT = [1, 0, 1, 4, 3];

function forestType(i: number, inp: ForestInput): number {
  const seen = new Set<number>([i]);
  let ring = [i];
  for (let step = 0; step < 2; step++) {
    const next: number[] = [];
    for (const a of ring) for (let e = 0; e < 6; e++) {
      const j = neighborIndex(a, e, inp.w, inp.h);
      if (j >= 0 && !seen.has(j)) { seen.add(j); next.push(j); }
    }
    ring = next;
  }
  let cold = 0, dry = 0, n = 0;
  for (const j of seen) {
    const t = inp.terrainAt(j);
    if (!t || t === 'Ocean' || t === 'Coast') continue;
    n++;
    if (t === 'Tundra') cold += 1;
    else if (t === 'Mountains') cold += 0.5;
    else if (t === 'Hills') cold += 0.25;
    else if (t === 'Desert') dry += 1;
    else if (t === 'Plains') dry += 0.35;
  }
  n = Math.max(1, n);
  const r = Math.floor(i / inp.w);
  const lat = Math.abs(r / Math.max(1, inp.h - 1) - 0.5) * 2;
  cold = cold / n + Math.max(0, lat - 0.75) * 1.5;
  dry /= n;
  if (cold > 0.3) return 0;
  if (cold > 0.12 && cold >= dry) return 1;
  if (dry > 0.45) return 4;
  if (dry > 0.28) return 3;
  return 2;
}

// Snapshot only the facts the scatter consumes. An open city admits no trees and is
// indistinguishable from closed ground. Climate includes the full two-ring neighbourhood,
// including changes to visibility. No callbacks or player views survive the build.
interface StandState { w: number; h: number; types: Int8Array; cities: Uint8Array }
const state = new WeakMap<Forest, StandState>();
const CLOSED = -2, FRINGE = -1;

export function buildForest(inp: ForestInput, previous?: Forest | null): Forest {
  const { w, h } = inp;
  const old = previous && state.get(previous);
  const reuse = old && old.w === w && old.h === h;
  const types = new Int8Array(w * h).fill(CLOSED);
  const cities = new Uint8Array(w * h);
  const dirty = new Uint8Array(w * h);
  let changed = !reuse;
  for (let i = 0; i < types.length; i++) {
    const t = inp.terrainAt(i);
    if (t === 'Forest') {
      types[i] = forestType(i, inp);
      cities[i] = +inp.isCity(i);
    } else if (t && OPEN.has(t) && !inp.isCity(i)) {
      for (let e = 0; e < 6; e++) {
        const j = neighborIndex(i, e, w, h);
        if (j >= 0 && inp.terrainAt(j) === 'Forest') { types[i] = FRINGE; break; }
      }
    }
    if (!old || !reuse) continue;
    if (types[i] === old.types[i] && cities[i] === old.cities[i]) continue;
    changed = true;
    dirty[i] = 1;
    if ((types[i] < 0 && old.types[i] < 0) || types[i] === old.types[i]) continue;
    // Forest membership or climate affects neighbouring homes and wobble samples.
    // nearestTile searches rounded row/column +/-1. Wobble shifts by <=.45R per
    // axis, plus at most half a column for odd rows. Rounded indices therefore
    // differ by <=1 before the searches and clamping cannot increase separation.
    const r = Math.floor(i / w), c = i % w;
    for (let row = Math.max(0, r - 3); row <= Math.min(h - 1, r + 3); row++) {
      dirty.fill(1, row * w + Math.max(0, c - 3), row * w + Math.min(w, c + 4));
    }
  }
  if (!changed && previous) return previous;
  const trees = reuse && previous ? previous.trees.filter(tr => !dirty[tr.tile]) : [];
  const R = HEX_SIZE;
  const ROW_STEP = STEP * 0.87;
  const maxX = centerX(w - 1, w) + R * 2;
  const maxY = centerY((h - 1) * w, w) + R;
  const rows = Math.ceil((maxY + R) / ROW_STEP);
  const cols = Math.ceil((maxX + R) / STEP);
  // Mark conservative rectangles of jitter-grid points in 8x8 blocks. The
  // nearest-tile search can reach 1.5 pitches from a centre before clamping.
  // Pad by one step for jitter + stagger and include the entire clamped fringe.
  const pitch = Math.ceil(cols / 8);
  const active = new Uint8Array(pitch * Math.ceil(rows / 8));
  for (let i = 0; i < types.length; i++) {
    if (types[i] === CLOSED || (reuse && !dirty[i])) continue;
    const cx = centerX(i, w) + R * 0.5, cy = centerY(i, w) + R * 0.5;
    const x0 = i % w === 0 ? 0 : Math.max(0, Math.floor(((cx - 1.5 * HEX_W) / STEP - 1) / 8));
    const x1 = i % w === w - 1 ? pitch : Math.min(pitch, Math.ceil(((cx + 1.5 * HEX_W) / STEP + 1) / 8));
    const y0 = i < w ? 0 : Math.max(0, Math.floor(((cy - 1.5 * ROW_H) / ROW_STEP - 1) / 8));
    const y1 = i >= w * (h - 1) ? Math.ceil(rows / 8) : Math.ceil(((cy + 1.5 * ROW_H) / ROW_STEP + 1) / 8);
    for (let b = y0; b < y1; b++) active.fill(1, b * pitch + x0, b * pitch + x1);
  }
  for (let gy = 0; gy < rows; gy++) {
    const offset = (gy >> 3) * pitch;
    for (let gx = 0; gx < cols; gx++) {
      if (!active[offset + (gx >> 3)]) { gx += 7; continue; }
      const x = (gx + 0.5 * (gy & 1) + (rnd(gx, gy, 811) - 0.5) * 0.9) * STEP - R * 0.5;
      const y = (gy + (rnd(gx, gy, 812) - 0.5) * 0.9) * ROW_STEP - R * 0.5;
      const i = nearestTile(x, y, w, h);
      if (types[i] === CLOSED || (reuse && !dirty[i])) continue;
      const dx = x - centerX(i, w);
      const dy = y - centerY(i, w);
      const d = Math.sqrt(dx * dx + dy * dy) / R;
      let home = i;
      let p: number;
      if (types[i] >= 0) {
        if (cities[i] && d < 0.62) continue;
        // Glades: a slow noise thins the wood in places, never to bare ground.
        // Clumps and glades: a slow noise swings the density, so a wood is never an orchard.
        p = 0.4 + 0.6 * Math.min(1, slow(x, y, R * 1.1, 821) * 1.7);
        // The wood thins toward open land on a ragged line, not along the hex edge.
        if (d > 0.5) {
          const a = Math.atan2(dy, dx);
          const e = ((Math.round((a / Math.PI) * 3) % 6) + 6) % 6;
          const j = neighborIndex(i, e, w, h);
          if (j >= 0 && types[j] < 0) p *= 1 - (d - 0.5) * (0.6 + 0.8 * slow(x, y, R * 0.5, 823));
        }
      } else if (d > 0.55) {
        // Stragglers: a few trees step out of a wood onto the open land beside it.
        const a = Math.atan2(dy, dx);
        const e = ((Math.round((a / Math.PI) * 3) % 6) + 6) % 6;
        const j = neighborIndex(i, e, w, h);
        if (j < 0 || types[j] < 0) continue;
        home = j;
        p = (d - 0.55) * 0.9 * (0.4 + slow(x, y, R * 0.8, 822));
      } else continue;
      if (rnd(gx, gy, 813) > p) continue;
      // The type of the hex the tree stands in, read through a slight wobble so stands meet on a ragged line.
      const wob = nearestTile(x + (slow(x, y, R * 0.7, 841) - 0.5) * R * 0.9, y + (slow(x, y, R * 0.7, 842) - 0.5) * R * 0.9, w, h);
      let ty = types[wob] >= 0 ? types[wob] : types[home];
      if (rnd(gx, gy, 819) < 0.05) ty = ACCENT[ty];
      // Within a stand one species leads; the rest of the type fills in around it.
      const list = TYPES[ty];
      const lead = Math.floor(slow(x, y, R * 1.4, 831) * list.length * 0.999);
      const [group, sprite] = rnd(gx, gy, 814) < 0.5 ? list[lead] : list[Math.floor(rnd(gx, gy, 815) * list.length)];
      const scale = (0.75 + 0.5 * rnd(gx, gy, 816)) * (group === 2 ? 0.8 : group === 3 ? 0.95 : 1) * (home === i ? 1 : 0.85);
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
  const forest = { trees, byTile };
  state.set(forest, { w, h, types, cities });
  return forest;
}

/** One tree, its trunk foot at (x, y); s is device px per world px. Far views draw half the trees, larger. */
export function drawTree(g: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, tr: Tree, s: number, far: boolean, alpha: number) {
  if (far && tr.rank > 0.5) return;
  const hgt = TREE_H * tr.scale * (far ? 1.25 : 1);
  const img = (hgt * s > 44 ? large : small)[tr.group]?.[tr.sprite] ?? small[tr.group]?.[tr.sprite];
  if (!img) return;
  g.globalAlpha = alpha;
  // A soft shadow on the ground, down and to the right of the light, so the tree stands on the land.
  g.fillStyle = 'rgba(46, 52, 30, 0.2)';
  g.beginPath();
  g.ellipse(tr.x + hgt * 0.12, tr.y + hgt * 0.02, hgt * 0.34, hgt * 0.11, 0, 0, Math.PI * 2);
  g.fill();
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
