// Organic terrain (the default look on S2; `?terrain=current` turns it off): forests, hills and mountains are
// read by connected region instead of one sprite per hex. A tile in a region skips the drawn glyphs; the forests
// themselves are painted from the tree library (forest.ts) and hills and mountains as relief.
//
// Regions are the connected components per feature type, with each tile's distance (in hex steps) to its region's
// edge, and a spine through every range of hills or mountains. They are computed only from what the viewer knows
// (`kindAt` returns null for unexplored tiles), so they reveal nothing beyond the explored edge. Pure: no canvas, so
// they are unit tested directly.
import type { Terrain } from '../types';
import { HEX_SIZE, neighborIndex } from './grid';

export type OrganicKind = 'Forest' | 'Hills' | 'Mountains';
export const organicKind = (t: Terrain | null | undefined): OrganicKind | null =>
  t === 'Forest' || t === 'Hills' || t === 'Mountains' ? t : null;

/** Regions this size or smaller keep the classic one-cluster-per-hex look (a grove, a few peaks). */
export const SMALL_REGION = 3;
/** A range this size or larger is a massif: big peaks along the spine. */
export const MASSIF = 8;
const EDGE_CAP = 7;

export interface Regions {
  w: number;
  h: number;
  /** Region id per tile, -1 for none. */
  id: Int32Array;
  /** Hex steps from the tile to the nearest tile outside its region (0 = on the edge), capped at 7. */
  edge: Int8Array;
  /** 1 when the tile lies on its region's spine (hills and mountains of at least SMALL_REGION + 1 tiles). */
  spine: Uint8Array;
  /** Per region: kind, size and tiles (ascending index). */
  kind: OrganicKind[];
  size: number[];
  tiles: number[][];
}

/**
 * Connected components per feature kind. A tile is on the edge when any in-map neighbour is not in
 * its region (unexplored neighbours count as outside: the viewer does not know the forest goes on).
 * Off-map neighbours do not make an edge.
 */
export function computeRegions(w: number, h: number, kindAt: (i: number) => OrganicKind | null): Regions {
  const n = w * h;
  const id = new Int32Array(n).fill(-1);
  const edge = new Int8Array(n).fill(-1);
  const spine = new Uint8Array(n);
  const kind: OrganicKind[] = [];
  const size: number[] = [];
  const tiles: number[][] = [];
  const kinds = new Array<OrganicKind | null>(n);
  for (let i = 0; i < n; i++) kinds[i] = kindAt(i);
  const stack: number[] = [];
  for (let i = 0; i < n; i++) {
    const k = kinds[i];
    if (!k || id[i] >= 0) continue;
    const r = kind.length;
    const list: number[] = [];
    id[i] = r;
    stack.push(i);
    while (stack.length) {
      const a = stack.pop()!;
      list.push(a);
      for (let e = 0; e < 6; e++) {
        const b = neighborIndex(a, e, w, h);
        if (b >= 0 && id[b] < 0 && kinds[b] === k) {
          id[b] = r;
          stack.push(b);
        }
      }
    }
    list.sort((x, y) => x - y);
    kind.push(k);
    size.push(list.length);
    tiles.push(list);
  }
  // Edge distance: multi-source BFS from the edge tiles of every region.
  const queue: number[] = [];
  for (let i = 0; i < n; i++) {
    if (id[i] < 0) continue;
    for (let e = 0; e < 6; e++) {
      const b = neighborIndex(i, e, w, h);
      if (b >= 0 && id[b] !== id[i]) {
        edge[i] = 0;
        queue.push(i);
        break;
      }
    }
  }
  for (let q = 0; q < queue.length; q++) {
    const a = queue[q];
    for (let e = 0; e < 6; e++) {
      const b = neighborIndex(a, e, w, h);
      if (b >= 0 && id[b] === id[a] && edge[b] < 0) {
        edge[b] = Math.min(EDGE_CAP, edge[a] + 1);
        queue.push(b);
      }
    }
  }
  // A region with no edge at all (it fills the map) is interior everywhere.
  for (let i = 0; i < n; i++) if (id[i] >= 0 && edge[i] < 0) edge[i] = EDGE_CAP;
  // Spines for ranges: the region's diameter path, plus one branch to the farthest flank in big ranges.
  for (let r = 0; r < kind.length; r++) {
    if (kind[r] === 'Forest' || size[r] <= SMALL_REGION) continue;
    const inR = (j: number) => j >= 0 && id[j] === r;
    const bfs = (sources: number[]) => {
      const dist = new Map<number, number>();
      const par = new Map<number, number>();
      const q = [...sources];
      for (const s of sources) dist.set(s, 0);
      for (let k = 0; k < q.length; k++) {
        const a = q[k];
        for (let e = 0; e < 6; e++) {
          const b = neighborIndex(a, e, w, h);
          if (!inR(b) || dist.has(b)) continue;
          dist.set(b, dist.get(a)! + 1);
          par.set(b, a);
          q.push(b);
        }
      }
      let far = sources[0];
      for (const [t, d] of dist) if (d > dist.get(far)! || (d === dist.get(far)! && t < far)) far = t;
      return { dist, par, far };
    };
    const a = bfs([tiles[r][0]]).far;
    const fromA = bfs([a]);
    const path: number[] = [];
    for (let t: number | undefined = fromA.far; t !== undefined; t = fromA.par.get(t)) path.push(t);
    for (const t of path) spine[t] = 1;
    if (size[r] >= MASSIF) {
      const fromSpine = bfs(path);
      if (fromSpine.dist.get(fromSpine.far)! >= 2) {
        for (let t: number | undefined = fromSpine.far; t !== undefined; t = fromSpine.par.get(t)) spine[t] = 1;
      }
    }
  }
  return { w, h, id, edge, spine, kind, size, tiles };
}

/** A compact per-tile signature of the organic state (region size bucket, edge depth, spine), so a change repaints only what it touches. */
export function organicSig(regions: Regions, i: number): number {
  const r = regions.id[i];
  if (r < 0) return 0;
  const s = regions.size[r];
  const bucket = s <= SMALL_REGION ? 1 : s < MASSIF ? 2 : 3;
  return 1 + bucket + 4 * (regions.edge[i] + 1) + 64 * regions.spine[i];
}

/** World-space reach of the organic sprites beyond their anchor tile (chunk gathering margin). */
export const ORGANIC_REACH = HEX_SIZE * 2.4;
