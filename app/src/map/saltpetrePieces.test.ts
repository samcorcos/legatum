import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
import { BED_SCALE, DETAIL_SCALE, SALTPETRE_HOUSE_PX, SALTPETRE_SETS, SALTPETRE_WORLD_PER_PX } from './saltpetrePieces';

const dir = resolve(__dirname, '../../public/terrain/library/saltpetre');

it('ships the saltpetre pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(SALTPETRE_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it('scales the boiling house to town house height and keeps every piece well inside its hex', () => {
  expect(SALTPETRE_HOUSE_PX * SALTPETRE_WORLD_PER_PX).toBeCloseTo(TOWN_HOUSE_WORLD);
  expect(BED_SCALE).toBeGreaterThan(DETAIL_SCALE);
  expect(203 * SALTPETRE_WORLD_PER_PX * BED_SCALE).toBeLessThan(HEX_SIZE * 0.5);
  expect(192 * SALTPETRE_WORLD_PER_PX).toBeLessThan(HEX_SIZE * 0.4);
});
