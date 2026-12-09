import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
import { DETAIL_SCALE, HEAP_SCALE, QUARTZ_HOUSE_PX, QUARTZ_SETS, QUARTZ_WORLD_PER_PX, SHED_SCALE } from './quartzPieces';

const dir = resolve(__dirname, '../../public/terrain/library/quartz');

it('ships the quartz mine pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(QUARTZ_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it('keeps crusher sheds/silos at town-house scale and stockpile anchors and details inside the hex', () => {
  // Tallest silo (shed-02) is 175 px -> ~8.7 world units (<= TOWN_HOUSE_WORLD).
  expect(175 * QUARTZ_WORLD_PER_PX * SHED_SCALE).toBeLessThanOrEqual(TOWN_HOUSE_WORLD);
  expect(QUARTZ_HOUSE_PX * QUARTZ_WORLD_PER_PX * SHED_SCALE).toBeLessThan(TOWN_HOUSE_WORLD);
  // Widest stockpile-and-conveyor anchor (heap-03) is 228 px -> ~11.6 world units (< HEX_SIZE * 0.45).
  expect(228 * QUARTZ_WORLD_PER_PX * HEAP_SCALE).toBeLessThan(HEX_SIZE * 0.45);
  expect(156 * QUARTZ_WORLD_PER_PX * DETAIL_SCALE).toBeLessThan(TOWN_HOUSE_WORLD);
  expect(193 * QUARTZ_WORLD_PER_PX * DETAIL_SCALE).toBeLessThan(HEX_SIZE * 0.35);
});
