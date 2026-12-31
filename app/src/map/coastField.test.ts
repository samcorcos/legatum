import { expect, it } from 'vitest';
import { blurField, blurRadius, coastGrid, updateCoastField } from './noise';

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

it('blurs stretches of one value to the same bits as sample by sample', () => {
  const plain = (f: Float32Array, w: number, h: number, sigma: number) => {
    const r = blurRadius(sigma), k = Float32Array.from({ length: 2 * r + 1 }, (_, i) => Math.exp(-((i - r) ** 2) / (2 * sigma * sigma)));
    const sum = k.reduce((a, b) => a + b, 0);
    k.forEach((v, i) => { k[i] = v / sum; });
    const pass = (at: (x: number, y: number) => number) => {
      const from = f.slice();
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) f[y * w + x] = k.reduce((acc, v, i) => acc + from[at(x + (i - r), y)] * v, 0);
    };
    const held = (v: number, n: number) => Math.min(n - 1, Math.max(0, v));
    pass((x, y) => y * w + held(x, w));
    const turn = f.slice();
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) f[y * w + x] = k.reduce((acc, v, i) => acc + turn[held(y + i - r, h) * w + x] * v, 0);
  };
  // Seas and lands far wider than the kernel, a narrow map, one hardly wider than a hex, and no flat stretch at all.
  for (const [w, h, side] of [[150, 90, 40], [150, 90, 7], [9, 120, 30], [2, 3, 1], [60, 50, 0]]) for (const sigma of [1.4, 4.25]) {
    const field = Float32Array.from({ length: w * h }, (_, i) => side ? (Math.floor(i % w / side) + Math.floor(Math.floor(i / w) / side)) % 3 === 0 ? 1 : 0 : i * 7919 % 101 / 101);
    const expected = field.slice();
    plain(expected, w, h, sigma);
    blurField(field, w, h, sigma);
    expect(new Uint32Array(field.buffer)).toEqual(new Uint32Array(expected.buffer));
  }
});
