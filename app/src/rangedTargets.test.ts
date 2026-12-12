import { expect, it } from 'vitest';
import { shootsOnTap } from './rangedTargets';
import type { PlayerView, UnitView } from './types';

// A 6x1 strip of flat grassland: your Archer at (0,0), an at-war rival city at (2,0).
function view(cityVisible: boolean): PlayerView {
  const tiles = Array.from({ length: 6 }, (_, q) => ({ terrain: 'Grassland', visible: q !== 2 || cityVisible, explored: true }));
  return {
    me: 0, team: 0, width: 6, height: 1, tiles,
    players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
    cities: [{ id: 1, owner: 1, pos: { q: 2, r: 0 } }],
    units: [], research: { known: [] }, diplomacy: null,
  } as unknown as PlayerView;
}
const archer = { id: 7, owner: 0, kind: 'Archer', pos: { q: 0, r: 0 }, ranged: 25, range: 2, strength: 15 } as unknown as UnitView;

it('a tap shoots an enemy city in range only while it is in sight', () => {
  expect(shootsOnTap(view(true), archer, { q: 2, r: 0 })).toBe(true);
  expect(shootsOnTap(view(false), archer, { q: 2, r: 0 })).toBe(false);
});

it('out of range, or for a melee unit, a tap stays a move', () => {
  expect(shootsOnTap(view(true), { ...archer, range: 1 }, { q: 2, r: 0 })).toBe(false);
  expect(shootsOnTap(view(true), { ...archer, kind: 'Spearman', ranged: 0 } as UnitView, { q: 2, r: 0 })).toBe(false);
});
