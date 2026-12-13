import { describe, expect, it } from 'vitest';
import { clicksToCity, tileCycle } from './tileCycle';
import type { PlayerView } from '../types';

const at = { q: 2, r: 3 };
const view = {
  me: 1,
  cities: [{ id: 5, owner: 1, pos: at }],
  units: [
    { id: 11, owner: 1, kind: 'Settler', military: false, pos: at, occupation_lock: null },
    { id: 12, owner: 1, kind: 'Spearman', military: true, pos: at, occupation_lock: null },
    { id: 13, owner: 1, kind: 'Spearman', military: true, pos: { q: 0, r: 0 }, occupation_lock: null },
  ],
  aircraft: [{ id: 21, city: 5 }],
} as unknown as PlayerView;

describe('tileCycle', () => {
  it('orders own military, own civilians, hangar aircraft, then the city', () => {
    expect(tileCycle(view, at)).toEqual([{ kind: 'unit', id: 12 }, { kind: 'unit', id: 11 }, { kind: 'air', id: 21 }, { kind: 'city', id: 5 }]);
  });
  it('counts the clicks still needed to reach the city', () => {
    expect(clicksToCity(view, at, null)).toBe(4);
    expect(clicksToCity(view, at, { kind: 'unit', id: 12 })).toBe(3);
    expect(clicksToCity(view, at, { kind: 'air', id: 21 })).toBe(1);
    expect(clicksToCity(view, at, { kind: 'city', id: 5 })).toBe(0);
  });
});
