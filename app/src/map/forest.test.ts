import { describe, expect, it } from 'vitest';
import { groundFeature, GROUND_KINDS } from './groundTerrain';
import { bannerShift, millTreePick, millTreeRole } from './millPieces';
import { buildForest } from './forest';
import { centerX, centerY } from './grid';

describe('buildForest coverage (#1882)', () => {
  it('populates both upper and lower halves of Forest tiles all the way to the bottom and right edges', () => {
    const w = 48;
    const h = 32;
    const forest = buildForest({
      w,
      h,
      terrainAt: () => 'Forest',
      isCity: () => false,
    });

    // Bottom 5 rows (previously row 28 was cut off ~1/3 down and rows 29-31 had zero trees).
    for (const r of [h - 5, h - 4, h - 3, h - 2, h - 1]) {
      for (const q of [0, 12, 24, w - 1]) {
        const idx = r * w + q;
        const ids = forest.byTile.get(idx) ?? [];
        const cy = centerY(idx, w);
        const cx = centerX(idx, w);
        const above = ids.filter((k) => forest.trees[k].y < cy).length;
        const below = ids.filter((k) => forest.trees[k].y > cy).length;
        const right = ids.filter((k) => forest.trees[k].x > cx).length;
        expect(ids.length, `tile (${q},${r}) total trees`).toBeGreaterThanOrEqual(10);
        expect(above, `tile (${q},${r}) upper-half trees`).toBeGreaterThanOrEqual(4);
        expect(below, `tile (${q},${r}) lower-half trees`).toBeGreaterThanOrEqual(4);
        expect(right, `tile (${q},${r}) right-half trees`).toBeGreaterThanOrEqual(4);
      }
    }
  });
});

describe('incremental forest', () => {
  it('retains the painter order and tile indices through fog, climate, settlement and resize changes', () => {
    const w = 19, h = 11;
    const terrains = ['Forest', 'Grassland', 'Plains', 'Tundra', null, 'Forest', 'Ocean', 'Mountains', 'Desert'] as const;
    const tiles = Array.from({ length: w * h }, (_, i) => terrains[(i * 11 + Math.floor(i / w)) % terrains.length]);
    const cities = new Set<number>();
    const input = { w, h, terrainAt: (i: number) => tiles[i], isCity: (i: number) => cities.has(i) };
    let forest = buildForest(input);
    const original = forest;
    const saved = structuredClone(original);
    const compare = () => {
      forest = buildForest(input, forest);
      const cold = buildForest(input);
      expect(forest.trees).toEqual(cold.trees);
      expect([...forest.byTile]).toEqual([...cold.byTile]);
      expect(buildForest(input, forest)).toBe(forest);
    };
    for (const i of [0, w - 1, w * (h - 1), w * h - 1, w * 5 + 9]) {
      tiles[i] = 'Forest';
      cities.add(i);
      compare();
      cities.delete(i);
      compare();
      tiles[i] = null;
      compare();
    }
    for (let i = w * 4; i < w * 7; i++) if (tiles[i] !== 'Forest') tiles[i] = 'Tundra';
    compare();
    tiles.fill(null);
    compare();
    expect(forest.trees).toHaveLength(0);
    tiles.fill('Forest');
    compare();
    input.w = h;
    input.h = w;
    compare();
    expect(original).toEqual(saved);
  });
});

describe('the 3D map\'s copy of this scatter (crates/render/src/forest.rs)', () => {
  it('plants the trees listed in the file both are checked against', async () => {
    const kinds = { F: 'Forest', G: 'Grassland', P: 'Plains', D: 'Desert', T: 'Tundra', H: 'Hills', M: 'Mountains', C: 'Coast', O: 'Ocean', '-': null } as const;
    // Mixed country, a wood to every rim of the map, and a cold belt with seas and unexplored gaps.
    const maps: [number, number, string, number[]][] = [
      [8, 7, 'FFGPFFFHFGDFPFTF', [20, 38, 39]],
      [4, 3, 'F', [5]],
      [6, 10, 'FFTFMF-FFCFOFFDDFP', [20, 21, 50]],
    ];
    const lines = maps.flatMap(([w, h, letters, cities]) => {
      const land = Array.from({ length: w * h }, (_, i) => letters[(i * 7 + Math.floor(i / w) * 3) % letters.length]).join('');
      const { trees } = buildForest({ w, h, terrainAt: (i) => kinds[land[i] as keyof typeof kinds], isCity: (i) => cities.includes(i) });
      const treeRows = trees.map((t) => {
        const row = [t.x.toFixed(3), t.y.toFixed(3), t.tile, t.group, t.sprite, t.scale.toFixed(3), +t.flip, t.rank.toFixed(3)];
        // Mills with no city below, a city to the right and a city to the left.
        if (w === 4 && t.tile <= 2) {
          const shift = bannerShift(t.tile, w, h, (i) => cities.includes(i));
          const { pick, log } = millTreePick(t.x, t.y);
          const role = millTreeRole(t.x - centerX(t.tile, w), t.y - centerY(t.tile, w), pick, shift);
          row.push(shift.toFixed(3), ['clear', 'logs', 'tree'].indexOf(role), log);
        }
        return row.join(' ');
      });
      return [`map ${w} ${h} ${land} ${cities.join()}`, ...treeRows];
    });
    const accents = GROUND_KINDS.flatMap((kind) => Array.from({ length: 64 }, (_, i) => {
      const f = groundFeature(kind, i % 8, Math.floor(i / 8));
      return f && [kind, i, f.x.toFixed(3), f.y.toFixed(3), f.size, f.image].join(' ');
    }).filter(Boolean));
    lines.unshift(...accents.map(String));
    await expect(`${lines.join('\n')}\n`).toMatchFileSnapshot('../../../crates/render/tests/fixtures/forest-web.txt');
  });
});
