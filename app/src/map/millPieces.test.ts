import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { SAWMILL_DOOR_PX, SAWMILL_W } from './millPieces';

const dir = resolve(__dirname, '../../public/terrain/library/mill');

it('ships the sawmills the loader asks for', () => {
  for (let n = 1; n <= 3; n++) expect(existsSync(`${dir}/sawmill-${String(n).padStart(2, '0')}.png`)).toBe(true);
});

it('draws the sawmill at the towns\' world scale: a door about 1.5 world units (worldScale.json)', () => {
  // The sprites are 160 px wide; their doors measure about SAWMILL_DOOR_PX of that.
  expect((SAWMILL_DOOR_PX * SAWMILL_W) / 160).toBeGreaterThan(1.3);
  expect((SAWMILL_DOOR_PX * SAWMILL_W) / 160).toBeLessThan(1.8);
});
