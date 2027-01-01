// A melee attack whose route reaches the target only on a later turn claims no fight this turn (#1551).
// @vitest-environment happy-dom
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard, ForecastSummary } from './ForecastCard';
import { useGame } from '../store';
import { exactOdds, unitAttackStrength, unitDefenseStrength } from '../combat';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast, UnitView } from '../types';

const at = (q: number, r: number) => ({ q, r });

function charge(horse: UnitView, defender: UnitView): BattleForecast {
  const atk = unitAttackStrength(horse.kind, horse.hp, 'Mongols', 0);
  const def = unitDefenseStrength(defender.kind, defender.hp, 'Plains', 0, 'Switzerland', 0);
  const odds = exactOdds(atk.total, def.total, horse.hp, defender.hp, false);
  return {
    attacker_strength: atk, defender_strength: def, win_chance: odds.win, loss_chance: odds.loss,
    expected_damage_to_attacker: odds.expToAtk, expected_damage_to_defender: odds.expToDef,
    attacker_hp: horse.hp, defender_hp: defender.hp, ranged: false,
  };
}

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
const byTestId = (id: string) => container.querySelector(`[data-testid="${id}"]`) as HTMLElement | null;

async function scene() {
  const v = await arenaView('Mongols');
  const horse = addUnit(v, 0, 'Horseman', at(8, 5));
  const guard = addUnit(v, 2, 'Spearman', at(10, 5));
  const city = addCity(v, 2, 'Bern', at(10, 5));
  return { v, horse, f: charge(horse, guard), target: city.pos };
}

describe('a melee attack that lands on a later turn', () => {
  it('the card says there is no attack this turn and shows no fight numbers', async () => {
    const { v, horse, f, target } = await scene();
    render(<ForecastCard forecast={f} ranged={false} view={v} unit={horse} target={target} reachTurns={2} routeWarning="Your Horseman is in the way and stays there this turn, so this unit takes a longer route." />);
    expect(byTestId('forecast-headline')!.textContent).toBe('No attack this turn');
    expect(byTestId('forecast-outcome')!.textContent).toBe('Your Horseman reaches Bern next turn and attacks then. This turn it only moves.');
    expect(container.querySelector('.forecast-sides')).toBeNull();
    expect(container.textContent).not.toMatch(/holds this turn|captured|health/i);
    expect(byTestId('route-warning')!.textContent).toContain('takes a longer route');
    expect(container.querySelector('.forecast')!.getAttribute('data-verdict')).toBe('later');
  });

  it('a pursuit ends this turn even if the target is too far away', async () => {
    const { v, horse, f, target } = await scene();
    v.cities = [];
    for (const Card of [ForecastCard, ForecastSummary]) {
      render(<Card forecast={f} ranged={false} view={v} unit={horse} target={target} reachTurns={2} />);
      expect(container.querySelector('.forecast-outcome')!.textContent).toBe("Your Horseman can't reach the enemy Spearman this turn. It moves closer, then needs a new order.");
    }
  });

  it('counts the turns when it is further than next turn, on the touch summary too', async () => {
    const { v, horse, f, target } = await scene();
    render(<ForecastSummary forecast={f} ranged={false} view={v} unit={horse} target={target} reachTurns={3} />);
    expect(container.textContent).toContain('No attack this turn');
    expect(container.textContent).toContain('reaches Bern in 3 turns');
    expect(container.textContent).not.toContain('→');
  });

  it('a unit that can still shoot keeps its shot and says only the melee attack waits (#1551 review)', async () => {
    const { v, horse, f, target } = await scene();
    const shot = { ...f, ranged: true };
    render(<ForecastCard forecast={f} ranged={false} view={v} unit={horse} target={target} reachTurns={2} shot={shot} />);
    expect(byTestId('forecast-headline')!.textContent).toBe('No melee attack this turn');
    expect(byTestId('forecast-shot-alt')!.textContent).toContain('Or shoot instead');
    render(<ForecastSummary forecast={f} ranged={false} view={v} unit={horse} target={target} reachTurns={2} canShoot />);
    expect(container.textContent).toContain('No melee attack this turn');
  });

  it('an attack that lands this turn keeps the full forecast', async () => {
    const { v, horse, f, target } = await scene();
    render(<ForecastCard forecast={f} ranged={false} view={v} unit={horse} target={target} reachTurns={1} />);
    expect(byTestId('forecast-headline')!.textContent).not.toBe('No attack this turn');
    expect(container.querySelector('.forecast-sides')).not.toBeNull();
  });
});
