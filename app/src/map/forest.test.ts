import { describe, expect, it } from 'vitest';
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
