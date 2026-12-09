import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
import { DETAIL_SCALE, OIL_HOUSE_PX, OIL_SETS, OIL_WORLD_PER_PX, RIG_SCALE, TANK_SCALE } from './oilPieces';

const dir = resolve(__dirname, '../../public/terrain/library/oil');

it('ships the oil well pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(OIL_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it('caps the derrick under 2x town house height and keeps tanks and details below house height inside the hex', () => {
  // Tallest derrick is 231 px -> ~13.4 world units (~1.52x TOWN_HOUSE_WORLD), well under 2x cap.
  expect(231 * OIL_WORLD_PER_PX * RIG_SCALE).toBeLessThan(TOWN_HOUSE_WORLD * 2);
  expect(OIL_HOUSE_PX * OIL_WORLD_PER_PX * TANK_SCALE).toBeLessThan(TOWN_HOUSE_WORLD);
  expect(162 * OIL_WORLD_PER_PX * DETAIL_SCALE).toBeLessThan(TOWN_HOUSE_WORLD);
  expect(194 * OIL_WORLD_PER_PX * DETAIL_SCALE).toBeLessThan(HEX_SIZE * 0.4);
});
