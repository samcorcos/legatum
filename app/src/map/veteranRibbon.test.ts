import { describe, expect, it } from 'vitest';
import type { PlayerView, UnitView } from '../types';
import { factionsOnMap, ribbonCoversUnit, showsName } from './render';

describe('ribbonCoversUnit', () => {
  const ribbon = { x: 100, y: 200, w: 90, h: 15 };
  it('ignores the veteran itself and units clear of the ribbon', () => {
    expect(ribbonCoversUnit(ribbon, 1, [{ id: 1, pos: { q: 0, r: 0 }, rect: { x: 110, y: 150, w: 40, h: 60 } }])).toBe(false);
    expect(ribbonCoversUnit(ribbon, 1, [{ id: 2, pos: { q: 0, r: 2 }, rect: { x: 110, y: 260, w: 40, h: 60 } }])).toBe(false);
  });
  it('flags a neighbour whose roundel or figure the ribbon would cover', () => {
    expect(ribbonCoversUnit(ribbon, 1, [{ id: 2, pos: { q: 0, r: 1 }, rect: { x: 150, y: 205, w: 40, h: 60 } }])).toBe(true);
  });
});

it("writes a veteran's name only once you have met its empire (#4677)", () => {
  const view = (met: number[]) => ({ team: 0, players: [{ id: 0, team: 0, faction: 'Rome' }, { id: 1, team: 1, faction: 'Egypt' }], diplomacy: { met, relations: [] } }) as unknown as PlayerView;
  const unit = (owner: number, name: string | null) => ({ owner, name }) as unknown as UnitView;
  const shows = (owner: number, met: number[], name: string | null = 'Falcons of Memphis') => showsName(unit(owner, name), factionsOnMap(view(met)));
  expect([shows(1, []), shows(1, [1]), shows(0, []), shows(255, [])]).toEqual([false, true, true, true]);
  expect(shows(1, [1], null)).toBe(false);
});
