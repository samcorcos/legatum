import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { SITE_COUNT, SITE_DOOR_PX, SITE_W, mineClears } from './minePieces';

const dir = resolve(__dirname, '../../public/terrain/library/mine');

it('ships the mine sites the loader asks for', () => {
  for (let n = 1; n <= SITE_COUNT; n++) expect(existsSync(`${dir}/site-${String(n).padStart(2, '0')}.png`)).toBe(true);
});

it("draws a mine's working at the towns' world scale: a door about 1.5 world units (worldScale.json)", () => {
  // The sites are 256 px wide; a working's door measures about SITE_DOOR_PX of that.
  expect((SITE_DOOR_PX * SITE_W) / 256).toBeGreaterThan(1.3);
  expect((SITE_DOOR_PX * SITE_W) / 256).toBeLessThan(1.8);
  expect(SITE_W).toBeLessThan(HEX_SIZE);
});

it('clears trees only where the site stands, and the clearing follows a banner shift', () => {
  expect(mineClears(0, 0)).toBe(true);
  expect(mineClears(0, HEX_SIZE * 0.6)).toBe(false);
  expect(mineClears(-HEX_SIZE * 0.22, 0, -HEX_SIZE * 0.22)).toBe(true);
});
