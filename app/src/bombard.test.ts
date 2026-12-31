import { describe, expect, it } from 'vitest';
import { afterOrderedHits, cityAtFloor, cityExposed, cityExposedLine } from './bombard';
import { strikeOutcome } from './forecastModel';
import { bombardText } from './ui/forecastWarnings';
import type { BattleForecast, CityView, Order, PlayerView, UnitView } from './types';

const players = [{ id: 0, team: 0 }, { id: 1, team: 1 }] as PlayerView['players'];
const city = (hp: number, population = 3) => ({ id: 7, pos: { q: 3, r: 3 }, hp, owner: 1, visible: true, population, name: 'Geneva' }) as unknown as CityView;
const unit = (owner: number, military = true) => ({ id: 9, owner, pos: { q: 3, r: 3 }, military }) as unknown as UnitView;

describe('exposed cities (rules 141)', () => {
  it('is exposed only at 0 health with nobody of its side inside', () => {
    expect(cityExposed({ units: [], players }, city(10))).toBe(false);
    expect(cityExposed({ units: [], players }, city(0))).toBe(true);
    expect(cityExposed({ units: [unit(1)], players }, city(0))).toBe(false);
    expect(cityExposed({ units: [unit(1, false)], players }, city(0))).toBe(true);
    expect(cityExposed({ units: [], players }, { ...city(0), visible: false })).toBe(false);
  });
  it('names the floor: exposed with one population left', () => {
    expect(cityAtFloor({ units: [], players }, city(0, 1))).toBe(true);
    expect(cityAtFloor({ units: [], players }, city(0, 2))).toBe(false);
    expect(cityAtFloor({ units: [unit(1)], players }, city(0, 1))).toBe(false);
    expect(cityExposedLine({ me: 1, units: [], players }, city(0, 1))).toMatch(/can capture it\. Move a unit in/);
  });
  it('tells the owner what to do and a rival what a hit does', () => {
    expect(cityExposedLine({ me: 1, units: [], players }, city(0))).toMatch(/Move a unit in/);
    expect(cityExposedLine({ me: 0, units: [], players }, city(0, 1))).toMatch(/can't kill its last population/);
    expect(cityExposedLine({ me: 0, units: [], players }, city(50))).toBeNull();
  });
  it('is never called undefended with another empire\'s unit inside, which may defend it (#4531)', () => {
    const three = [...players, { id: 2, team: 2 }] as PlayerView['players'];
    for (const me of [0, 1]) for (const population of [1, 3]) {
      expect(cityExposedLine({ me, units: [unit(2)], players: three }, city(0, population))).toBeNull();
      expect(cityExposedLine({ me, units: [unit(2, false)], players: three }, city(0, population))).toMatch(/^Undefended/);
    }
  });

  it('counts your other shots and strikes on the city first, so a wasted hit says so (#4380)', () => {
    const at = city(0).pos;
    const shot = (id: number, target = at): Order => ({ type: 'RangedAttack', unit: id, target });
    const strike = (plane: number): Order => ({ type: 'AirStrike', plane, target: at });
    const after = (population: number, orders: Order[], defence = false) => {
      const view = { me: 0, cities: [{ ...city(0, population), has_air_defence: defence }], aircraft: [{ id: 20, owner: 0, kind: 'Bomber' }, { id: 21, owner: 0, kind: 'StealthBomber' }] } as unknown as PlayerView;
      return afterOrderedHits({ bombard: { population, population_lost: population > 1 ? 1 : 0 } } as BattleForecast, view, orders, 1, at);
    };
    // Its own queued shot, one elsewhere, and a move are not other hits.
    expect(after(2, [shot(1), shot(2, { q: 0, r: 0 }), { type: 'MoveUnit', unit: 3, to: at }]).bombard).toEqual({ population: 2, population_lost: 1 });
    const wasted = after(2, [shot(2)]);
    expect(bombardText(wasted, 'Geneva', false)).toEqual({ title: 'Adds nothing at Geneva',
      detail: 'Your other attacks already take it to 1 population. Move a melee unit in to take it.', note: 'The shot does nothing unless an enemy unit moves in.' });
    expect(strikeOutcome(wasted, true)).toBe('No effect: your other attacks already take it to 1 population');
    expect(bombardText(after(3, [shot(2)]), 'Geneva', false)).toMatchObject({ title: 'Kills 1 population', detail: 'Geneva has 3 population; it will have 1 with your other attacks.' });
    // At its last population no other attack is to blame.
    expect(bombardText(after(1, [shot(2)]), 'Geneva', false)).toMatchObject({ title: "Can't hurt Geneva", note: 'The shot does nothing unless an enemy unit moves in.' });
    // An Air Defence stops one strike, never a Stealth Bomber's.
    expect(after(2, [strike(20)]).bombard?.population_lost).toBe(0);
    expect(after(2, [strike(20)], true).bombard?.population_lost).toBe(1);
    expect(after(2, [strike(21)], true).bombard?.population_lost).toBe(0);
  });
});
