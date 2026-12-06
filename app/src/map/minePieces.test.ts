import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { HEAP_COUNT, HEAP_W, WORKS_COUNT, WORKS_DOOR_PX, WORKS_W, mineClears } from './minePieces';

const dir = resolve(__dirname, '../../public/terrain/library/mine');

it('ships the mine sprites the loader asks for', () => {
  for (let n = 1; n <= HEAP_COUNT; n++) expect(existsSync(`${dir}/heap-${String(n).padStart(2, '0')}.png`)).toBe(true);
  for (let n = 1; n <= WORKS_COUNT; n++) expect(existsSync(`${dir}/works-${String(n).padStart(2, '0')}.png`)).toBe(true);
});

it('draws the mine working at the towns\' world scale: a door about 1.5 world units (worldScale.json)', () => {
  // The sprites are 160 px wide; the ore house's door measures about WORKS_DOOR_PX of that.
  expect((WORKS_DOOR_PX * WORKS_W) / 160).toBeGreaterThan(1.3);
  expect((WORKS_DOOR_PX * WORKS_W) / 160).toBeLessThan(1.8);
  expect(HEAP_W).toBeLessThan(WORKS_W);
});

it('clears trees only near the working, and the clearing follows a banner shift', () => {
  expect(mineClears(0, 0)).toBe(true);
  expect(mineClears(0, HEX_SIZE * 0.8)).toBe(false);
  expect(mineClears(-HEX_SIZE * 0.22, 0, -HEX_SIZE * 0.22)).toBe(true);
});
