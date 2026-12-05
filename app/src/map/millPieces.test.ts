import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { LOGS_W, SAWMILL_W, millTreeRole } from './millPieces';

const dir = resolve(__dirname, '../../public/terrain/library/mill');

it('ships the mill sprites the loader asks for', () => {
  for (let n = 1; n <= 8; n++) expect(existsSync(`${dir}/logs-${String(n).padStart(2, '0')}.png`)).toBe(true);
  for (let n = 1; n <= 3; n++) expect(existsSync(`${dir}/sawmill-${String(n).padStart(2, '0')}.png`)).toBe(true);
});

it('clears the trees where the sawmill stands, fells about a third round it, and keeps the rest of the wood', () => {
  expect(millTreeRole(0, 0, 0.9)).toBe('clear');
  expect(millTreeRole(0, HEX_SIZE * 0.45, 0.1)).toBe('logs');
  expect(millTreeRole(0, HEX_SIZE * 0.45, 0.9)).toBe('tree');
  expect(millTreeRole(0, HEX_SIZE * 0.8, 0.1)).toBe('tree');
  // A log stack is smaller than the sawmill, and the sawmill fits well inside its hex.
  expect(LOGS_W).toBeLessThan(SAWMILL_W / 1.5);
  expect(SAWMILL_W).toBeLessThan(HEX_SIZE);
});
