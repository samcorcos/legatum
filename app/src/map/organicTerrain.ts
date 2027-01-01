// Which connected wood, group of hills or range each tile belongs to, for the grid line that outlines them.
// Computed only from what the viewer knows (`kindAt` returns null for unexplored tiles), so it reveals nothing beyond
// the explored edge.
import type { Terrain } from '../types';
import { neighborIndex } from './grid';

export type OrganicKind = 'Forest' | 'Hills' | 'Mountains';
export const organicKind = (t: Terrain | null | undefined): OrganicKind | null =>
  t === 'Forest' || t === 'Hills' || t === 'Mountains' ? t : null;

/** A range this size or smaller is a few lone peaks. */
export const SMALL_REGION = 3;

export interface Regions {
  /** Region id per tile, -1 for none. */
  id: Int32Array;
  /** How many tiles each region has. */
  size: number[];
}

/** Connected components per feature kind. */
export function computeRegions(w: number, h: number, kindAt: (i: number) => OrganicKind | null): Regions {
  const kinds = Array.from({ length: w * h }, (_, i) => kindAt(i));
  const id = new Int32Array(w * h).fill(-1);
  const size: number[] = [];
  const stack: number[] = [];
  for (let i = 0; i < kinds.length; i++) {
    if (!kinds[i] || id[i] >= 0) continue;
    const r = size.push(0) - 1;
    id[i] = r;
    stack.push(i);
    while (stack.length) {
      const a = stack.pop()!;
      size[r]++;
      for (let e = 0; e < 6; e++) {
        const b = neighborIndex(a, e, w, h);
        if (b >= 0 && id[b] < 0 && kinds[b] === kinds[i]) {
          id[b] = r;
          stack.push(b);
        }
      }
    }
  }
  return { id, size };
}
