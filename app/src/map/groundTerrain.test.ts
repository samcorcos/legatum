import { describe, expect, it } from 'vitest';
import { groundFeature, type GroundKind } from './groundTerrain';

const adjacent = (c: number, r: number): [number, number][] => {
  const dirs = r & 1
    ? [[1, 0], [1, 1], [0, 1], [-1, 0], [0, -1], [1, -1]]
    : [[1, 0], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1]];
  return dirs.map(([dc, dr]) => [c + dc, r + dr]);
};

describe('painted ground accents', () => {
  it('keeps features sparse, separated, and off tile centres', () => {
    for (const kind of ['Grassland', 'Plains', 'Desert'] as GroundKind[]) {
      let count = 0;
      for (let r = 0; r < 32; r++) for (let c = 0; c < 32; c++) {
        const feature = groundFeature(kind, c, r);
        expect(groundFeature(kind, c, r)).toEqual(feature);
        if (!feature) continue;
        count++;
        expect(Math.hypot(feature.x, feature.y)).toBeGreaterThanOrEqual(15);
        expect(Math.hypot(feature.x, feature.y)).toBeLessThan(19);
        expect(adjacent(c, r).every(([nc, nr]) => !groundFeature(kind, nc, nr))).toBe(true);
      }
      expect(count).toBeGreaterThan(45);
      expect(count).toBeLessThan(135);
    }
  });
});
