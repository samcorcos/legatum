import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { LOGS_W, SAWMILL_DOOR_PX, SAWMILL_W, millTreePick, millTreeRole } from './millPieces';
import { buildForest } from './forest';
import type { Terrain } from '../types';

const dir = resolve(__dirname, '../../public/terrain/library/mill');

it('ships the mill sprites the loader asks for', () => {
  for (let n = 1; n <= 8; n++) expect(existsSync(`${dir}/logs-${String(n).padStart(2, '0')}.png`)).toBe(true);
  for (let n = 1; n <= 3; n++) expect(existsSync(`${dir}/sawmill-${String(n).padStart(2, '0')}.png`)).toBe(true);
});

it('clears the trees where the sawmill stands, fells about half round it, and keeps the rest of the wood', () => {
  expect(millTreeRole(0, 0, 0.9)).toBe('clear');
  expect(millTreeRole(0, HEX_SIZE * 0.45, 0.1)).toBe('logs');
  expect(millTreeRole(0, HEX_SIZE * 0.45, 0.9)).toBe('tree');
  expect(millTreeRole(0, HEX_SIZE * 0.8, 0.1)).toBe('tree');
  // Stepped aside from a city banner, the clearing moves with the sawmill.
  expect(millTreeRole(-HEX_SIZE * 0.22, 0, 0.9, -HEX_SIZE * 0.22)).toBe('clear');
});

it('draws the sawmill at the towns\' world scale: a door about 1.5 world units (worldScale.json)', () => {
  // The sprites are 160 px wide; their doors measure about SAWMILL_DOOR_PX of that.
  expect((SAWMILL_DOOR_PX * SAWMILL_W) / 160).toBeGreaterThan(1.3);
  expect((SAWMILL_DOOR_PX * SAWMILL_W) / 160).toBeLessThan(1.8);
  expect(LOGS_W).toBeLessThan(SAWMILL_W);
});

it('keeps a mill\'s felled trees and log art unchanged when distant forest is explored and the tree list is rebuilt', () => {
  const w = 24, h = 24;
  const mill = 18 * w + 12, far = 3 * w + 12;
  const looks = (revealFar: boolean) => {
    const terrainAt = (i: number): Terrain | null => (i === mill || (revealFar && i === far) ? 'Forest' : 'Grassland');
    const forest = buildForest({ w, h, terrainAt, isCity: () => false });
    return (forest.byTile.get(mill) ?? []).map((k) => { const t = forest.trees[k]; return `${t.x},${t.y}:${JSON.stringify(millTreePick(t.x, t.y))}`; }).sort();
  };
  const before = looks(false);
  expect(before.length).toBeGreaterThan(10);
  expect(looks(true)).toEqual(before);
});
