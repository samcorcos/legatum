import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { HEAP_SCALE, MINE_HOUSE_PX, MINE_SETS, MINE_WORLD_PER_PX, TOWN_HOUSE_WORLD, mineClears } from './minePieces';

const dir = resolve(__dirname, '../../public/terrain/library/mine');

it('ships the mine pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(MINE_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it("draws a mine's ore house as tall as the towns' houses, and keeps every piece well inside its hex", () => {
  expect(MINE_HOUSE_PX * MINE_WORLD_PER_PX).toBeCloseTo(TOWN_HOUSE_WORLD);
  // The widest working (184 px) and the widest heap (195 px) stay well inside a hex (72 world units across).
  expect(184 * MINE_WORLD_PER_PX).toBeLessThan(HEX_SIZE * 0.5);
  expect(195 * MINE_WORLD_PER_PX * HEAP_SCALE).toBeLessThan(HEX_SIZE * 0.6);
});

it('clears trees only where the pieces stand, and the clearing follows a banner shift', () => {
  expect(mineClears(0, 0)).toBe(true);
  expect(mineClears(0, HEX_SIZE * 0.8)).toBe(false);
  expect(mineClears(-HEX_SIZE * 0.22, 0, -HEX_SIZE * 0.22)).toBe(true);
});
