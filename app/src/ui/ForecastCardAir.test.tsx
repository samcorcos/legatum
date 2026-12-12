// An air strike on a walled city: a strike Air Defence stops never reaches the Walls, so the card never says the hit breaks them;
// the target picker names the Walls apart from the city's health.
// @vitest-environment happy-dom
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard } from './ForecastCard';
import { strikeOutcome } from './AirWing';
import { useGame } from '../store';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast } from '../types';

const at = (q: number, r: number) => ({ q, r });

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState({ orders: [[]], seat: 0 });
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});
const render = (ui: ReactElement) => act(() => root.render(ui));

// A strike that would break the city's Walls (40 of the 60 dealt hit the Walls, which have 40 left).
const strike: BattleForecast = {
  attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] },
  win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 0, expected_damage_to_defender: 60,
  attacker_hp: 100, defender_hp: 200, ranged: true,
  walls: { tier: 1, covered: 1, percent: 100, hp: 40, max_hp: 100, expected_damage: 40, break_chance: 100 },
};

describe('an air strike on a walled city', () => {
  it('says the hit breaks the Walls only when the strike lands', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Archer', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    render(<ForecastCard forecast={strike} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain('This hit breaks them');
    const met = { ...strike, air_defence: { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 } };
    render(<ForecastCard forecast={met} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).not.toContain('This hit breaks them');
    expect(container.querySelector('[data-testid="forecast-walls"]')).toBeNull();
  });

  it('lists the Walls apart from the city health in the target picker, and names a certain result as the card does', () => {
    expect(strikeOutcome(strike, true)).toBe('−40 Walls · −20 city health');
    expect(strikeOutcome({ ...strike, expected_damage_to_defender: 30, walls: { ...strike.walls!, expected_damage: 30 } }, true)).toBe('−30 Walls');
    expect(strikeOutcome({ ...strike, walls: undefined }, false)).toBe('−60 health');
    expect(strikeOutcome({ ...strike, win_chance: 100 }, true)).toBe('Drops it to 0 health');
    expect(strikeOutcome({ ...strike, win_chance: 100, walls: undefined }, false)).toBe('Destroys it');
    expect(strikeOutcome({ ...strike, expected_damage_to_defender: 0, walls: undefined }, false)).toBe('No damage');
    // Rules 144: damage to spare after a fallen city's garrison reaches its people.
    expect(strikeOutcome({ ...strike, win_chance: 100, spill: { population: 3, population_lost: 1, destroys: false } }, true)).toBe('Destroys the garrison · −1 population');
    expect(strikeOutcome({ ...strike, win_chance: 100, spill: { population: 1, population_lost: 1, destroys: true } }, true)).toBe('Destroys the garrison and the city');
  });
});
