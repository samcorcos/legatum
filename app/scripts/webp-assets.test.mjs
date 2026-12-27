// The hosted build serves bundled PNG art as WebP (vite-plugin-webp.ts): small art must stay pixel-exact, alpha included.
import { mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import sharp from 'sharp';
import { cachedPngToWebp, pngToWebp, pruneWebpCache } from '../vite-plugin-webp.ts';

const raw = async (buf) => (await sharp(buf).ensureAlpha().raw().toBuffer({ resolveWithObject: true }));
const sprite = (size) => {
  const data = Buffer.alloc(size * size * 4);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    const i = (y * size + x) * 4;
    const inside = (x - size / 2) ** 2 + (y - size / 2) ** 2 < (size / 2.5) ** 2;
    data.set(inside ? [(x * 7) % 256, (y * 5) % 256, 120, 255] : [0, 0, 0, 0], i);
  }
  return sharp(data, { raw: { width: size, height: size, channels: 4 } }).png().toBuffer();
};

describe('pngToWebp', () => {
  it('encodes a small sprite losslessly with its alpha', async () => {
    const png = await sprite(128);
    const webp = await pngToWebp(png);
    expect(webp).not.toBeNull();
    const [a, b] = await Promise.all([raw(png), raw(webp)]);
    expect(b.info.width).toBe(128);
    expect(Buffer.compare(a.data, b.data)).toBe(0);
  });

  it('encodes a large painted image lossy but keeps alpha exact', async () => {
    const png = await sprite(512);
    const webp = await pngToWebp(png);
    expect(webp).not.toBeNull();
    const [a, b] = await Promise.all([raw(png), raw(webp)]);
    for (let i = 3; i < a.data.length; i += 4) if (a.data[i] !== b.data[i]) throw new Error(`alpha differs at ${i}`);
  });

  it('keeps flat art lossless at any size', async () => {
    const size = 512, data = Buffer.alloc(size * size * 4);
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) data.set((x >> 4) % 2 ? [200, 30, 30, 255] : [20, 20, 20, 0], (y * size + x) * 4);
    const png = await sharp(data, { raw: { width: size, height: size, channels: 4 } }).png().toBuffer();
    const webp = await pngToWebp(png);
    expect(webp).not.toBeNull();
    const [a, b] = await Promise.all([raw(png), raw(webp)]);
    for (let i = 0; i < a.data.length; i += 4) {
      if (a.data[i + 3] !== b.data[i + 3]) throw new Error(`alpha differs at ${i}`);
      if (a.data[i + 3] && (a.data[i] !== b.data[i] || a.data[i + 1] !== b.data[i + 1] || a.data[i + 2] !== b.data[i + 2])) throw new Error(`colour differs at ${i}`);
    }
  });

  it('is deterministic', async () => {
    const png = await sprite(64);
    expect(Buffer.compare(await pngToWebp(png), await pngToWebp(png))).toBe(0);
  });

  it('caches encoded WebP, recovers from corrupt entries, prunes stale keys, and ignores unusable cache dirs', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'legatum-webp-cache-'));
    try {
      const png = await sprite(64);
      const used = new Set();
      const first = await cachedPngToWebp(png, dir, used);
      expect(first).not.toBeNull();
      const entries = readdirSync(dir).filter((f) => f.endsWith('.webp'));
      expect(entries).toHaveLength(1);
      const cachedPath = join(dir, entries[0]);
      const mtimeBefore = statSync(cachedPath).mtimeMs;
      const second = await cachedPngToWebp(png, dir, used);
      expect(second).not.toBeNull();
      expect(Buffer.compare(first, second)).toBe(0);
      expect(statSync(cachedPath).mtimeMs).toBe(mtimeBefore);

      // Corrupt 0-byte .webp is treated as a miss and repaired.
      writeFileSync(cachedPath, Buffer.alloc(0));
      const repaired = await cachedPngToWebp(png, dir, used);
      expect(repaired).not.toBeNull();
      expect(Buffer.compare(first, repaired)).toBe(0);

      // Stale entries are pruned while active entries stay.
      const stale = join(dir, `${'0'.repeat(64)}.webp`);
      writeFileSync(stale, Buffer.from('stale'));
      pruneWebpCache(dir, used);
      expect(readdirSync(dir)).toEqual(entries);

      // Replacing .webp with .skip exercises the null-result cache path.
      rmSync(cachedPath);
      writeFileSync(cachedPath.replace(/\.webp$/, '.skip'), '');
      expect(await cachedPngToWebp(png, dir)).toBeNull();

      // An unusable cache path (a regular file, ENOTDIR) degrades cleanly to a miss.
      const blocker = join(dir, 'not-a-dir');
      writeFileSync(blocker, 'x');
      const fallback = await cachedPngToWebp(png, join(blocker, 'nested'));
      expect(fallback).not.toBeNull();
      expect(Buffer.compare(first, fallback)).toBe(0);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
