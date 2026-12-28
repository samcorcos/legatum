import { expect, it } from 'vitest';
import { hasRangedShot, rangedEnemyAt, shootsOnTap } from './rangedTargets';
import { BARBARIAN } from './barbarians';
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
const archer = { id: 7, owner: 0, kind: 'Archer', pos: { q: 0, r: 0 }, moves_left: 2, ranged: 25, range: 2, strength: 15 } as unknown as UnitView;

it('a tap shoots an enemy city in range only while it is in sight', () => {
  expect(shootsOnTap(view(true), archer, { q: 2, r: 0 })).toBe(true);
  expect(shootsOnTap(view(false), archer, { q: 2, r: 0 })).toBe(false);
});

it('out of range, or for a melee unit, a tap stays a move', () => {
  expect(shootsOnTap(view(true), { ...archer, range: 1 }, { q: 2, r: 0 })).toBe(false);
  expect(shootsOnTap(view(true), { ...archer, kind: 'Spearman', ranged: 0 } as UnitView, { q: 2, r: 0 })).toBe(false);
});

it('Move only redirects a pure ranged unit onto a clear, legal field shot', () => {
  const v = view(true);
  const pos = v.cities[0].pos;
  v.cities = [];
  v.units = [{ ...archer, id: 8, owner: 1, pos, military: true }];
  expect(shootsOnTap(v, archer, pos, 'move')).toBe(true);
  expect(shootsOnTap(v, { ...archer, kind: 'Cataphract' }, pos, 'move')).toBe(false);
  expect(shootsOnTap(v, { ...archer, moves_left: 0 }, pos, 'move')).toBe(false);
  expect(shootsOnTap(v, { ...archer, range: 1 }, pos, 'move')).toBe(false);
  v.tiles[1].terrain = 'Forest';
  expect(shootsOnTap(v, archer, pos, 'move')).toBe(false);
});

it('Move still enters a city that a normal tap shoots', () => {
  const v = view(true);
  const pos = v.cities[0].pos;
  expect(shootsOnTap(v, archer, pos, 'move')).toBe(false);
  expect(shootsOnTap(v, archer, pos, 'normal')).toBe(true);
});

it('a tap walks into an empty camp; only Ranged Attack shoots it', () => {
  const v = view(true);
  const pos = v.cities[0].pos;
  v.cities = [];
  v.barbarian_camps = [{ pos, visible: true }];
  expect(shootsOnTap(v, archer, pos)).toBe(false);
  expect(shootsOnTap(v, archer, pos, 'move')).toBe(false);
  expect(shootsOnTap(v, archer, pos, 'ranged')).toBe(true);
  // The Ranged Attack order stays on offer, but never as the reason to lead with a shot.
  expect(rangedEnemyAt(v, pos)).toBe(true);
  expect(hasRangedShot(v, archer)).toBe(true);
  expect(hasRangedShot(v, archer, false)).toBe(false);
});

it('a tap still shoots a camp with a defender on it', () => {
  const v = view(true);
  const pos = v.cities[0].pos;
  v.cities = [];
  v.barbarian_camps = [{ pos, visible: true }];
  v.units = [{ ...archer, id: 8, owner: BARBARIAN, kind: 'Spearman', ranged: 0, pos, military: true }];
  expect(shootsOnTap(v, archer, pos)).toBe(true);
  expect(hasRangedShot(v, archer, false)).toBe(true);
});
