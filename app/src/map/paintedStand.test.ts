import sharp from 'sharp';
import { describe, expect, it } from 'vitest';
import { fileURLToPath } from 'node:url';
import { paintedStand, seatedBase } from './sprites';

const read = async (name: string) => paintedStand(new Uint8ClampedArray(await sharp(fileURLToPath(new URL(`../assets/units/${name}-256.png`, import.meta.url))).resize(64, 64).ensureAlpha().raw().toBuffer()));

describe('a painted unit on the 3D map stands on one base', () => {
  it.each(['tank', 'main-battle-tank', 'landship', 'panzer', 'mechanised-infantry', 'artillery', 'rocket-artillery', 'hunter-killer'])('%s: its own stand lies on the owner\'s', async (name) => {
    const stand = (await read(name))!, { rx, ry, down } = seatedBase(stand);
    // It ended above the usual base, so both showed.
    expect(stand.bottom).toBeLessThan(0.9);
    expect(stand.bottom + down).toBeCloseTo(0.9 + ry);
    expect(rx).toBeGreaterThanOrEqual(stand.half);
  });

  it.each(['rifleman', 'spearman', 'knight', 'field-cannon'])('%s stays as it is', async (name) => {
    expect(seatedBase(await read(name))).toEqual({ rx: 0.27, ry: 0.09, down: 0 });
  });

  it('keeps the usual base for a picture that can\'t be read', () => {
    expect(paintedStand(new Uint8ClampedArray(64 * 64 * 4))).toBeNull();
    expect(seatedBase(null)).toEqual({ rx: 0.27, ry: 0.09, down: 0 });
  });
});
