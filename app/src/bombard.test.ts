import { describe, expect, it } from 'vitest';
import { cityExposed, cityExposedLine } from './bombard';
import type { CityView, PlayerView, UnitView } from './types';

const players = [{ id: 0, team: 0 }, { id: 1, team: 1 }] as PlayerView['players'];
const city = (hp: number, population = 3) => ({ id: 7, pos: { q: 3, r: 3 }, hp, owner: 1, visible: true, population, name: 'Geneva' }) as unknown as CityView;
const unit = (owner: number, military = true) => ({ id: 9, owner, pos: { q: 3, r: 3 }, military }) as unknown as UnitView;

describe('exposed cities (rules 138)', () => {
  it('is exposed only at 0 health with nobody of its side inside', () => {
    expect(cityExposed({ units: [], players }, city(10))).toBe(false);
    expect(cityExposed({ units: [], players }, city(0))).toBe(true);
    expect(cityExposed({ units: [unit(1)], players }, city(0))).toBe(false);
    expect(cityExposed({ units: [unit(1, false)], players }, city(0))).toBe(true);
    expect(cityExposed({ units: [], players }, { ...city(0), visible: false })).toBe(false);
  });
  it('tells the owner what to do and a rival what a hit does', () => {
    expect(cityExposedLine({ me: 1, units: [], players }, city(0))).toMatch(/Move a unit in/);
    expect(cityExposedLine({ me: 0, units: [], players }, city(0, 1))).toMatch(/next hit destroys it/);
    expect(cityExposedLine({ me: 0, units: [], players }, city(50))).toBeNull();
  });
});
