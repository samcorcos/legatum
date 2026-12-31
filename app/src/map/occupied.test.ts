import { expect, it } from 'vitest';
import type { Faction, PlayerView } from '../types';
import { FACTION_PALETTE } from '../theme';
import { contrast, mapFactionColor, markEdge } from './style';
import { occupiedCityAt } from './occupied';

const FACTIONS = Object.keys(FACTION_PALETTE) as Faction[];

it('edges every stripe in a tone that stands out from it, so no owner’s colour reads as shadow (#4607)', () => {
  // '#888888' is an empire not met yet.
  for (const color of [...FACTIONS.map(mapFactionColor), '#888888']) expect(contrast(color, markEdge(color)), color).toBeGreaterThan(3.5);
});

it('knows which occupied city a tile belongs to, and nothing of a city that is free', () => {
  const city = (id: number, q: number, occupied_from: number | null) => ({ id, name: `C${id}`, owner: 1, occupied_from, pos: { q, r: 1 } });
  const view = {
    me: 0, width: 12, height: 3, cities: [city(1, 1, 0), city(2, 8, null)],
    // The last tile is nobody's, and the one before belongs to an empire that occupies nothing.
    tiles: Array.from({ length: 36 }, (_, i) => ({ owner: i === 35 ? null : i === 34 ? 2 : 1 })),
  } as unknown as PlayerView;
  expect(occupiedCityAt(view, { q: 1, r: 1 })?.id).toBe(1);
  expect(occupiedCityAt(view, { q: 2, r: 1 })?.id).toBe(1);
  expect(occupiedCityAt(view, { q: 8, r: 1 })).toBeNull();
  expect(occupiedCityAt(view, { q: 7, r: 1 })).toBeNull();
  expect(occupiedCityAt(view, { q: 10, r: 2 })).toBeNull();
  expect(occupiedCityAt(view, { q: 9, r: 2 })).toBeNull();
});
