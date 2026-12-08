import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
import { DETAIL_SCALE, PASTURE_SETS, PASTURE_SHELTER_PX, PASTURE_WORLD_PER_PX, PEN_SCALE, SHELTER_SCALE } from './pasturePieces';

const dir = resolve(__dirname, '../../public/terrain/library/pasture');

it('ships the pasture pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(PASTURE_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it('keeps the fence pen as the anchor piece and shelters smaller than town houses, well inside a hex', () => {
  expect(PASTURE_SHELTER_PX * PASTURE_WORLD_PER_PX * SHELTER_SCALE).toBeLessThan(TOWN_HOUSE_WORLD);
  expect(PEN_SCALE).toBeGreaterThan(SHELTER_SCALE);
  expect(PEN_SCALE).toBeGreaterThan(DETAIL_SCALE);
  // Widest pen (192 px) and widest shelter (201 px) stay well inside a hex (72 world units across).
  expect(192 * PASTURE_WORLD_PER_PX * PEN_SCALE).toBeLessThan(HEX_SIZE * 0.5);
  expect(201 * PASTURE_WORLD_PER_PX * SHELTER_SCALE).toBeLessThan(HEX_SIZE * 0.3);
});
