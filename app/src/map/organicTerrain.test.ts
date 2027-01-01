import { describe, expect, it } from 'vitest';
import { computeRegions, organicKind, type OrganicKind } from './organicTerrain';
import type { Terrain } from '../types';

const W = 20;
const H = 16;
const at = (c: number, r: number) => r * W + c;

/** A map from a list of painted tiles; everything else is Grassland. */
function map(paint: [number, number, Terrain][]): Terrain[] {
  const t: Terrain[] = new Array(W * H).fill('Grassland');
  for (const [c, r, k] of paint) t[at(c, r)] = k;
  return t;
}
const block = (c0: number, r0: number, c1: number, r1: number, k: Terrain): [number, number, Terrain][] => {
  const out: [number, number, Terrain][] = [];
  for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) out.push([c, r, k]);
  return out;
};
const regionsOf = (t: Terrain[], explored: (i: number) => boolean = () => true) => computeRegions(W, H, (i) => (explored(i) ? organicKind(t[i]) : null));

describe('computeRegions', () => {
  it('finds connected components per kind, with sizes', () => {
    const t = map([...block(2, 2, 5, 5, 'Forest'), [10, 3, 'Forest'], [11, 3, 'Forest'], [10, 8, 'Mountains'], [11, 8, 'Mountains'], [12, 8, 'Hills']]);
    const R = regionsOf(t);
    expect([[2, 2], [10, 3], [12, 8], [11, 8]].map(([c, r]) => R.size[R.id[at(c, r)]])).toEqual([16, 2, 1, 2]);
    expect(R.size).toHaveLength(4);
    expect(R.id[at(2, 2)]).toBe(R.id[at(5, 5)]);
    expect(R.id[at(10, 3)]).not.toBe(R.id[at(2, 2)]);
    // Hills next to mountains are a separate region.
    expect(R.id[at(12, 8)]).not.toBe(R.id[at(11, 8)]);
    expect(R.id[at(0, 0)]).toBe(-1);
  });
});

describe('fog of war', () => {
  // The viewer knows only the west half of the map.
  const known = (i: number) => i % W < 10;
  const base = map([...block(2, 2, 14, 9, 'Forest'), ...[4, 5, 6, 7, 8, 9, 10, 11, 12].map((c): [number, number, Terrain] => [c, 12, 'Mountains'])]);
  const other = base.slice();
  // Different (secret) terrain in the unexplored east.
  for (let i = 0; i < W * H; i++) if (!known(i)) other[i] = (['Desert', 'Mountains', 'Forest', 'Hills'] as Terrain[])[i % 4];

  it('builds regions only from explored tiles: unexplored terrain changes nothing', () => {
    const a = regionsOf(base, known);
    const b = regionsOf(other, known);
    expect([...a.id]).toEqual([...b.id]);
    expect(a.size).toEqual(b.size);
  });
});

describe('kinds', () => {
  it('only forests, hills and mountains are organic', () => {
    const all: Terrain[] = ['Ocean', 'Coast', 'Grassland', 'Plains', 'Forest', 'Hills', 'Desert', 'Tundra', 'Mountains'];
    expect(all.map(organicKind).filter(Boolean) as OrganicKind[]).toEqual(['Forest', 'Hills', 'Mountains']);
  });
});
