// The Keshig's forecast is the ordinary charge card with the shot as one line under its head: both options, each with its key, never picked silently.
// @vitest-environment happy-dom
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard } from './ForecastCard';
import { useGame } from '../store';
import { MELEE_VS_MOUNTED_LABEL, MOUNTED_VS_RANGED_LABEL, addFightClassBonus, classBonusStrength, exactOdds, unitAttackStrength, unitDefenseStrength, unitRangedStrength } from '../combat';
import { unitStatsFor } from '../data';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast, UnitKind, UnitView } from '../types';

const at = (q: number, r: number) => ({ q, r });

/** The forecast the core gives for a Keshig against `target`: a shot (fights as ranged) or a charge (as mounted). */
function forecast(keshig: UnitView, target: UnitView, shot: boolean): BattleForecast {
  const atk = shot ? unitRangedStrength(keshig.kind, keshig.hp, 'Mongols', 0) : unitAttackStrength(keshig.kind, keshig.hp, 'Mongols', 0);
  addFightClassBonus(atk, keshig.kind, target.kind as UnitKind, true, shot, 'Mongols');
  const def = unitDefenseStrength(target.kind as UnitKind, target.hp, 'Plains', target.fortify, 'Byzantium', 0);
  addFightClassBonus(def, target.kind as UnitKind, keshig.kind, false, shot, 'Byzantium');
  const odds = exactOdds(atk.total, def.total, keshig.hp, target.hp, shot);
  return {
    attacker_strength: atk, defender_strength: def, win_chance: odds.win, loss_chance: shot ? 0 : odds.loss,
    expected_damage_to_attacker: shot ? 0 : odds.expToAtk, expected_damage_to_defender: odds.expToDef,
    attacker_hp: keshig.hp, defender_hp: target.hp, ranged: shot,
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
const byTestId = (id: string) => container.querySelector(`[data-testid="${id}"]`) as HTMLElement;

async function scene(targetKind: UnitKind = 'Spearman') {
  const v = await arenaView('Mongols');
  const keshig = addUnit(v, 0, 'Cataphract', at(8, 5));
  const target = addUnit(v, 2, targetKind, at(9, 5));
  return { v, keshig, target };
}

describe('the shoot-or-charge forecast', () => {
  it('is the ordinary charge card, with the shot as one line under its head, each with its key', async () => {
    const { v, keshig, target } = await scene();
    render(<ForecastCard forecast={forecast(keshig, target, false)} ranged={false} shot={forecast(keshig, target, true)} view={v} unit={keshig} target={target.pos} />);
    const card = container.querySelector('.forecast') as HTMLElement;
    expect(card.querySelector('.forecast-kind')!.textContent).toContain('Charge');
    expect(card.querySelector('.forecast-kind')!.textContent).toContain('Right-click');
    // The visual matchup stays: both sides with their health bars.
    expect(card.querySelectorAll('.forecast-sides').length).toBe(1);
    const alt = byTestId('forecast-shot-alt');
    expect(alt.textContent).toContain('Or shoot instead');
    expect(alt.textContent).toContain('R, then click');
    expect(alt.textContent).toContain('you lose no health');
    expect(alt.textContent).not.toContain("can't take a city");
  });

  it('shows the shot against a spear line at its own strengths, with no spear bonus', async () => {
    const { v, keshig, target } = await scene('Spearman');
    const shot = forecast(keshig, target, true), charge = forecast(keshig, target, false);
    render(<ForecastCard forecast={charge} ranged={false} shot={shot} view={v} unit={keshig} target={target.pos} />);
    expect(byTestId('forecast-shot-alt').textContent).toContain(`Strength ${shot.attacker_strength.total} vs ${shot.defender_strength.total}`);
    const spear = classBonusStrength(unitStatsFor('Byzantium', 'Spearman').strength);
    expect(shot.defender_strength.parts.some(([label]) => label === MELEE_VS_MOUNTED_LABEL)).toBe(false);
    expect(charge.defender_strength.parts).toContainEqual([MELEE_VS_MOUNTED_LABEL, spear]);
    // So the shot is the stronger fight against the spear line.
    expect(shot.defender_strength.total).toBeLessThan(charge.defender_strength.total);
  });

  it('gives the Keshig the mounted bonus against an archer only when it charges', async () => {
    const { keshig, target } = await scene('Archer');
    const rider = classBonusStrength(unitStatsFor('Mongols', keshig.kind).strength);
    expect(forecast(keshig, target, false).attacker_strength.parts).toContainEqual([MOUNTED_VS_RANGED_LABEL, rider]);
    expect(forecast(keshig, target, true).attacker_strength.parts.some(([label]) => label === MOUNTED_VS_RANGED_LABEL)).toBe(false);
  });

  it('names the button and a tap on touch, never a key or a click', async () => {
    const { v, keshig, target } = await scene();
    render(<ForecastCard forecast={forecast(keshig, target, false)} ranged={false} shot={forecast(keshig, target, true)} touch view={v} unit={keshig} target={target.pos} />);
    expect(byTestId('forecast-shot-alt').textContent).toContain('Ranged Attack, then tap');
    expect(byTestId('forecast-shot-alt').textContent).not.toContain('click');
  });

  it('says a shot cannot take a city', async () => {
    const { v, keshig } = await scene();
    const city = addCity(v, 2, 'Nara', at(9, 6), false);
    const target = addUnit(v, 2, 'Spearman', city.pos);
    render(<ForecastCard forecast={forecast(keshig, target, false)} ranged={false} shot={forecast(keshig, target, true)} view={v} unit={keshig} target={city.pos} />);
    expect(byTestId('forecast-shot-alt').textContent).toContain("A shot can't take a city");
  });

  it('says when the shot would do nothing at a fallen, empty city (#4380)', async () => {
    const { v, keshig, target } = await scene();
    const city = addCity(v, 2, 'Nara', at(9, 6), false);
    const shot = { ...forecast(keshig, target, true), bombard: { population: 1, population_lost: 0 } };
    render(<ForecastCard forecast={forecast(keshig, target, false)} ranged={false} shot={shot} view={v} unit={keshig} target={city.pos} />);
    const alt = byTestId('forecast-shot-alt').textContent;
    expect(alt).toContain("Can't hurt Nara.");
    expect(alt).toContain('The shot does nothing unless an enemy unit moves in.');
    expect(alt).not.toContain('Strength');
  });

  it('a card with no shot says why, beside the charge', async () => {
    const { v, keshig, target } = await scene();
    render(<ForecastCard forecast={forecast(keshig, target, false)} ranged={false} view={v} unit={keshig} target={target.pos} bowNote="No shot from here: this unit shoots only at a target next to it, and the target is 3 tiles away. Right-click to charge it." />);
    expect(byTestId('forecast-shot-why').textContent).toContain('Right-click to charge it');
    expect(container.querySelector('[data-testid="forecast-shot-alt"]')).toBeNull();
  });
});
