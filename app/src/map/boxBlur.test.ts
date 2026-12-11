import { describe, expect, it } from 'vitest';
import { boxBlurRGBA } from './noise';

// The original per-channel kernel, kept as the reference the faster one must match.
function reference(px: Uint8ClampedArray, w: number, h: number, sigma: number) {
  const n = 3;
  const wIdeal = Math.sqrt((12 * sigma * sigma) / n + 1);
  let wl = Math.floor(wIdeal);
  if (wl % 2 === 0) wl--;
  const m = Math.round((12 * sigma * sigma - n * wl * wl - 4 * n * wl - 3 * n) / (-4 * wl - 4));
  const sizes = Array.from({ length: n }, (_, i) => (i < m ? wl : wl + 2));
  const a = Float32Array.from(px), b = new Float32Array(px.length);
  const pass = (src: Float32Array, dst: Float32Array, r: number, horizontal: boolean) => {
    const inv = 1 / (2 * r + 1);
    const [outer, inner] = horizontal ? [h, w] : [w, h];
    for (let o = 0; o < outer; o++)
      for (let ch = 0; ch < 4; ch++) {
        const at = (i: number) => { const c = i < 0 ? 0 : i >= inner ? inner - 1 : i; return src[4 * (horizontal ? o * w + c : c * w + o) + ch]!; };
        let acc = 0;
        for (let i = -r; i <= r; i++) acc += at(i);
        for (let i = 0; i < inner; i++) { dst[4 * (horizontal ? o * w + i : i * w + o) + ch] = acc * inv; acc += at(i + r + 1) - at(i - r); }
      }
  };
  for (const size of sizes) { const r = (size - 1) / 2; if (r <= 0) continue; pass(a, b, r, true); pass(b, a, r, false); }
  px.set(a);
}

describe('boxBlurRGBA', () => {
  it('matches the reference kernel, edges included', () => {
    for (const [w, h, sigma] of [[37, 23, 2.5], [64, 9, 6], [5, 40, 1.2], [1, 1, 3]] as const) {
      const src = new Uint8ClampedArray(w * h * 4).map((_, i) => (i * 2654435761) >>> 24);
      const want = src.slice(), got = src.slice();
      reference(want, w, h, sigma);
      boxBlurRGBA(got, w, h, sigma);
      for (let i = 0; i < src.length; i++) expect(Math.abs(got[i]! - want[i]!)).toBeLessThanOrEqual(1);
    }
  });

  it('blurs a 1600x960 canvas quickly', () => {
    const px = new Uint8ClampedArray(1600 * 960 * 4).fill(128);
    const t = performance.now();
    boxBlurRGBA(px, 1600, 960, 4);
    expect(performance.now() - t).toBeLessThan(2000);
  });
});
