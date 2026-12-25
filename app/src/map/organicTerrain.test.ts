import { describe, expect, it } from 'vitest';
import { neighborIndex } from './grid';
import { computeRegions, organicKind, organicSig, type OrganicKind } from './organicTerrain';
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
  it('finds connected components per kind, with sizes and tiles', () => {
    const t = map([...block(2, 2, 5, 5, 'Forest'), [10, 3, 'Forest'], [11, 3, 'Forest'], [10, 8, 'Mountains'], [11, 8, 'Mountains'], [12, 8, 'Hills']]);
    const R = regionsOf(t);
    const sizes = R.kind.map((k, r) => `${k}:${R.size[r]}`).sort();
    expect(sizes).toEqual(['Forest:16', 'Forest:2', 'Hills:1', 'Mountains:2']);
    expect(R.id[at(2, 2)]).toBe(R.id[at(5, 5)]);
    expect(R.id[at(10, 3)]).not.toBe(R.id[at(2, 2)]);
    // Hills next to mountains are a separate region.
    expect(R.id[at(12, 8)]).not.toBe(R.id[at(11, 8)]);
    expect(R.id[at(0, 0)]).toBe(-1);
  });

  it('measures each tile’s distance to its region’s edge', () => {
    const t = map(block(2, 2, 8, 8, 'Forest'));
    const R = regionsOf(t);
    expect(R.edge[at(2, 2)]).toBe(0);
    expect(R.edge[at(8, 5)]).toBe(0);
    expect(R.edge[at(3, 4)]).toBe(1);
    expect(R.edge[at(5, 5)]).toBe(3);
  });

  it('treats the map edge as more of the region but unexplored tiles as outside', () => {
    const t = map(block(0, 0, 4, 4, 'Forest'));
    const R = regionsOf(t);
    expect(R.edge[at(0, 0)]).toBeGreaterThan(0); // off-map neighbours do not make an edge
    const fogged = regionsOf(t, (i) => i !== at(2, 2));
    expect(fogged.id[at(2, 2)]).toBe(-1);
    for (let e = 0; e < 6; e++) expect(fogged.edge[neighborIndex(at(2, 2), e, W, H)]).toBe(0);
  });

  it('runs a spine along a long range', () => {
    const line: [number, number, Terrain][] = [2, 3, 4, 5, 6, 7, 8, 9].map((c) => [c, 6, 'Mountains']);
    const R = regionsOf(map(line));
    for (const [c] of line) expect(R.spine[at(c, 6)]).toBe(1);
  });

  it('gives small ranges and forests no spine', () => {
    const R = regionsOf(map([[2, 2, 'Mountains'], [3, 2, 'Mountains'], ...block(6, 6, 9, 9, 'Forest')]));
    expect([...R.spine].every((v) => v === 0)).toBe(true);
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
    expect([...a.edge]).toEqual([...b.edge]);
    expect([...a.spine]).toEqual([...b.spine]);
  });

  it('a known tile beside the unknown is an edge, not interior, so the wood thins there', () => {
    const R = regionsOf(base, known);
    expect(R.edge[at(9, 5)]).toBe(0);
  });

  it('the per-tile signature changes when exploring reveals more of a region, so its chunks repaint', () => {
    const a = regionsOf(base, known);
    const b = regionsOf(base, () => true);
    expect(organicSig(a, at(9, 5))).not.toBe(organicSig(b, at(9, 5)));
    expect(organicSig(a, at(0, 0))).toBe(0);
  });
});

describe('kinds', () => {
  it('only forests, hills and mountains are organic', () => {
    const all: Terrain[] = ['Ocean', 'Coast', 'Grassland', 'Plains', 'Forest', 'Hills', 'Desert', 'Tundra', 'Mountains'];
    expect(all.map(organicKind).filter(Boolean) as OrganicKind[]).toEqual(['Forest', 'Hills', 'Mountains']);
  });
});
