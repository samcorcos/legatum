import { expect, it } from 'vitest';
import { blurField, coastGrid, updateCoastField } from './noise';

it('matches a fresh shoreline blur and its edge mask after reveals, repeats and rewinds', () => {
  const w = 139, h = 101, sigma = 6.5 / 3;
  const samples = Int32Array.from({ length: w * h }, (_, i) => Math.floor(i % w / 6) + 24 * Math.floor(i / w / 8));
  const grid = coastGrid(w, h, 24 * 13, (x, y) => samples[y * w + x]);
  const field = new Float32Array(samples.length);
  const sum = new Int32Array((w + 1) * (h + 1));
  const tiles = new Uint8Array(24 * 13);
  let previous: Uint8Array | null = null;
  for (const ids of [[], [0], [311], [152], [], [152], [311], [0], [0, 311], [17, 22, 95], [245]]) {
    for (const i of ids) tiles[i] ^= 1;
    updateCoastField(field, sum, grid, sigma, previous, tiles);
    const expected = Float32Array.from(samples, i => tiles[i]);
    blurField(expected, w, h, sigma);
    expect(new Uint32Array(field.buffer)).toEqual(new Uint32Array(expected.buffer));
    const prefix = new Int32Array(sum.length);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const k = (y + 1) * (w + 1) + x + 1, a = expected[y * w + x];
      prefix[k] = prefix[k - 1] + prefix[k - w - 1] - prefix[k - w - 2] + +(a > 0.002 && a < 0.998);
    }
    expect(sum).toEqual(prefix);
    previous = tiles.slice();
  }
});
