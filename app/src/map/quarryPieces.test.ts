import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
import { CUT_SCALE, QUARRY_HOUSE_PX, QUARRY_SETS, QUARRY_WORLD_PER_PX } from './quarryPieces';

const dir = resolve(__dirname, '../../public/terrain/library/quarry');

it('ships the quarry pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(QUARRY_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it("draws a quarry's mason shed as tall as the towns' houses, and keeps every piece well inside its hex", () => {
  expect(QUARRY_HOUSE_PX * QUARRY_WORLD_PER_PX).toBeCloseTo(TOWN_HOUSE_WORLD);
  // The widest working (192 px) and the widest stepped cut face (198 px) stay well inside a hex (72 world units across).
  expect(192 * QUARRY_WORLD_PER_PX).toBeLessThan(HEX_SIZE * 0.5);
  expect(198 * QUARRY_WORLD_PER_PX * CUT_SCALE).toBeLessThan(HEX_SIZE * 0.6);
});
