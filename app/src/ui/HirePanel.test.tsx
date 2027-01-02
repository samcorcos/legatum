// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { beforeAll, beforeEach, expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { neighbors } from '../hex';
import { useGame } from '../store';
import type { HireSite, PlayerView } from '../types';
import { CityHire, HirePanel } from './HirePanel';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
let base: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Celts', 'Rome', 'A', 'B'));
  base = client.view(0);
});
let view: PlayerView;
const city = () => view.cities.find((c) => c.owner === view.me)!;
beforeEach(() => {
  view = structuredClone(base);
  view.economy.gold = 500;
  view.hire = { sites: [], next_camp: 6, soldiers: [{ unit: 'Spearman', gold: 80 }, { unit: 'Archer', gold: 132 }],
    upkeep: { free: false, free_slots_left: 0, rate: 1, gold_per_turn_after: 3 } };
  useGame.setState({ orders: [[]], errors: [[]], seat: 0, selection: null });
});
function show(node: React.ReactNode): HTMLElement {
  const box = document.createElement('div');
  act(() => createRoot(box).render(node));
  return box;
}
const buttons = (box: HTMLElement) => [...box.querySelectorAll<HTMLButtonElement>('.hire-row .prod')];

it('a city with no camp to hire at greys its soldiers out, and a click does nothing', () => {
  const box = show(<CityHire view={view} city={city()} />);
  expect(box.textContent).toContain('A camp may appear in your land at the end of turn 6.');
  expect(buttons(box).map((b) => b.disabled)).toEqual([true, true]);
  act(() => { buttons(box)[0].disabled = false; buttons(box)[0].click(); });
  expect(useGame.getState().selection).toBeNull();
});

it('lists each soldier’s strength, moves and upkeep, and opens its details', () => {
  const at = neighbors(city().pos)[0], sites: HireSite[] = [{ at, soldier_at: neighbors(at)[0] }];
  view.hire!.sites = sites;
  const box = show(<HirePanel view={view} at={at} />);
  expect([...box.querySelectorAll('[data-testid=hire-facts]')].map((e) => e.textContent)).toEqual(['20 strength · 2 moves', '15 ranged · 8 strength · 2 moves']);
  expect(box.querySelector('[data-testid=hire-upkeep]')!.textContent).toMatch(/Upkeep: −1/);
  expect(box.querySelector('[aria-label="Details of Archer"]')).not.toBeNull();
  useGame.setState({ views: [view] });
  act(() => buttons(box)[0].click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'HireUnit', camp: at, kind: 'Spearman' }]);
});

it('another city names the capital when it is the one that hires', () => {
  view.hire!.sites = [{ at: neighbors(city().pos)[0], capital: true }];
  expect(show(<CityHire view={view} city={city()} />).textContent).toContain('Celtic cities don’t train soldiers. Hire them at your capital.');
  view.hire!.sites = [{ at: city().pos, capital: true }];
  expect(show(<CityHire view={view} city={city()} />).textContent).toContain('Move a unit away first: the soldier needs a free tile in or beside the city.');
});
