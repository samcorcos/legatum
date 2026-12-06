// A ground tile whose painted texture failed to load (loadGroundArt settles every job, so a failure is a supported path)
// must keep the pen-mark fallback: drawGroundFeature reports it did not draw, even where no accent sprite is planned.
import { describe, expect, it } from 'vitest';
import {
  drawGroundFeature,
  groundFeature,
  GROUND_KINDS,
  loadGroundArt,
  requestWaterTexture,
  WATER_KINDS,
  waterArtArrivals,
  waterArtEpoch,
  waterTexture,
} from './groundTerrain';

describe('painted ground fallback', () => {
  it('reports not drawn for every tile when the texture is missing', () => {
    const g = {} as CanvasRenderingContext2D;
    for (const kind of GROUND_KINDS) {
      let plain = 0;
      for (let c = 0; c < 12; c++) for (let r = 0; r < 12; r++) {
        if (!groundFeature(kind, c, r)) plain++;
        expect(drawGroundFeature(g, kind, c, r, 1)).toBe(false);
      }
      expect(plain).toBeGreaterThan(0);
    }
  });

  it('keeps water art off loadGroundArt startup and falls back cleanly until lazy load arrives', async () => {
    const requested: string[] = [];
    const origImage = globalThis.Image;
    class FakeImage {
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      set src(url: string) {
        requested.push(url);
        queueMicrotask(() => this.onerror?.());
      }
    }
    (globalThis as unknown as { Image: typeof FakeImage }).Image = FakeImage;
    try {
      await loadGroundArt();
    } finally {
      (globalThis as unknown as { Image: typeof origImage }).Image = origImage;
    }
    expect(requested.some((u) => u.includes('/coast/') || u.includes('/ocean/'))).toBe(false);
    expect(WATER_KINDS).toEqual(['Coast', 'Ocean']);
    expect(waterArtEpoch()).toBe(0);
    expect(waterArtArrivals(0)).toEqual([]);
    for (const kind of WATER_KINDS) {
      expect(waterTexture(kind)).toBeUndefined();
      expect(requestWaterTexture(kind)).toBeUndefined();
    }
  });
});
