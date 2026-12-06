// A ground tile whose painted texture failed to load (loadGroundArt settles every job, so a failure is a supported path)
// must keep the pen-mark fallback: drawGroundFeature reports it did not draw, even where no accent sprite is planned.
import { describe, expect, it } from 'vitest';
import {
  drawGroundFeature,
  groundFeature,
  GROUND_KINDS,
  loadGroundArt,
  onTerrainArtLoad,
  requestTerrainTexture,
  terrainArtArrivals,
  terrainArtEpoch,
  WATER_KINDS,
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

  it('keeps lazy terrain art off loadGroundArt startup and uses fallbacks until it arrives', async () => {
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
    expect(requested.some((u) => /\/(coast|ocean|tundra)\//.test(u))).toBe(false);
    expect(WATER_KINDS).toEqual(['Coast', 'Ocean']);
    expect(terrainArtEpoch()).toBe(0);
    expect(terrainArtArrivals(0)).toEqual([]);
    for (const kind of WATER_KINDS) {
      expect(waterTexture(kind)).toBeUndefined();
      expect(requestTerrainTexture(kind)).toBeUndefined();
    }
  });

  it('requests Tundra once and tells terrain renderers when it can replace the fallback', async () => {
    const originalImage = globalThis.Image;
    const requests: string[] = [];
    let redraws = 0;
    const unsubscribe = onTerrainArtLoad(() => redraws++);
    class LoadedImage {
      onload: (() => void) | null = null;
      set src(url: string) {
        requests.push(url);
        queueMicrotask(() => this.onload?.());
      }
    }
    (globalThis as unknown as { Image: typeof LoadedImage }).Image = LoadedImage;
    try {
      const epoch = terrainArtEpoch();
      expect(requestTerrainTexture('Tundra')).toBeUndefined();
      expect(requestTerrainTexture('Tundra')).toBeUndefined();
      expect(requests).toEqual(['/terrain/ground/tundra/texture-1024.webp']);
      await new Promise<void>((resolve) => setTimeout(resolve, 0));
      expect(requestTerrainTexture('Tundra')).toBeInstanceOf(LoadedImage);
      expect(requests).toHaveLength(1);
      expect(terrainArtArrivals(epoch)).toEqual(['terrain:Tundra']);
      expect(redraws).toBe(1);
    } finally {
      unsubscribe();
      (globalThis as unknown as { Image: typeof originalImage }).Image = originalImage;
    }
  });
});
