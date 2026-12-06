// A ground tile whose painted texture failed to load (loadGroundArt settles every job, so a failure is a supported path)
// must keep the pen-mark fallback: drawGroundFeature reports it did not draw, even where no accent sprite is planned.
import { describe, expect, it } from 'vitest';
import { drawGroundFeature, groundFeature, GROUND_KINDS, WATER_KINDS, waterTexture } from './groundTerrain';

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

  it('reports water textures missing until loaded so solid water fallback stays intact', () => {
    expect(WATER_KINDS).toEqual(['Coast', 'Ocean']);
    for (const kind of WATER_KINDS) {
      expect(waterTexture(kind)).toBeUndefined();
    }
  });
});
