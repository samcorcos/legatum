// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../../store';
import { FixtureClient } from '../../test/fixtureEngine';
import type { CityOrders } from '../trays/useCityOrders';
import { cityStats } from '../trays/cityCards';
import { CityPage } from './CityPage';

let container: HTMLElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

async function egypt() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Egypt', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const mine = client.debugState().cities.find((c) => c.owner === 0)!;
  mine.population = 2;
  mine.food = 0;
  mine.producing = { kind: 'Building', building: 'Granary' };
  const view = client.view(0);
  const city = view.cities.find((c) => c.id === mine.id)!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  const show = () => {
    const act_ = { producing: city.detail!.producing, queue: [] } as unknown as CityOrders;
    act(() => root.render(<CityPage city={{ ...city }} view={view} act={act_} onClose={() => {}} onDetail={() => {}} />));
  };
  return { city, view, show };
}

it('offers Grow instead only while an Egyptian city has surplus Food', async () => {
  const { city, show } = await egypt();
  const grow = city.detail!.options.find((o) => o.item.kind === 'Project' && o.item.project === 'Grow')!;
  grow.yields!.total.food = 2 * city.population + 1;
  show();
  expect(container.querySelector('[data-testid="egypt-grow-instead"]')).not.toBeNull();
  grow.yields!.total.food = 2 * city.population;
  show();
  expect(container.querySelector('[data-testid="egypt-grow-instead"]')).toBeNull();
});

it('counts the turns until a starving city loses population', async () => {
  const { city, show } = await egypt();
  Object.assign(city.detail!, { turns_to_grow: null, turns_to_starve: 3 });
  show();
  const text = container.querySelector('[data-testid="city-page-city"]')!.textContent;
  expect(text).toContain('StarvingLoses 1 population in 3 turns');
  expect(text).not.toContain('Next tile');
});

it('says what takes the surplus Food when a city is not growing', async () => {
  const { city, view, show } = await egypt();
  Object.assign(city.detail!, { turns_to_grow: null, turns_to_starve: null });
  const row = () => { show(); return container.querySelector('[data-testid="city-page-city"]')!.textContent; };
  expect(row()).toContain('Food builds instead');
  view.actions = { ...view.actions, tomb: { working: true, turns: 1, target: 15, site: city.id, tomb: null, blocker: null } };
  expect(row()).toContain('Paused');
  expect(container.querySelector('[data-testid="city-page-now"] small')!.textContent).toContain('Waits for the Royal\u00a0Tomb');
  view.actions = { ...view.actions, tomb: undefined };
  // Grow chosen this turn: the row counts the turns from its Food, and the build chosen now decides, not last turn's.
  const grow = city.detail!.options.find((o) => o.item.kind === 'Project' && o.item.project === 'Grow')!;
  useGame.setState({ orders: [[{ type: 'SetProduction', city: city.id, item: grow.item }]] });
  expect(row()).toMatch(/Grows to 3 in \d+ turns?/);
  useGame.setState({ orders: [[]] });
  city.detail!.yields = { ...city.detail!.yields, sources: [] };
  expect(row()).toContain('Not growing');
});

it("the tray's growth figure says what takes the Food too", async () => {
  const { city, view } = await egypt();
  Object.assign(city.detail!, { turns_to_grow: null, turns_to_starve: null });
  const tip = () => cityStats(view, city, []).find((s) => s.key === 'grow')!.tip;
  expect(tip()).toContain('surplus Food goes into the build');
  view.actions = { ...view.actions, tomb: { working: true, turns: 1, target: 15, site: city.id, tomb: null, blocker: null } };
  expect(tip()).toBe('Working on the Royal Tomb: this city does not build or grow.');
  view.actions = { ...view.actions, tomb: undefined };
});

it('calls a city held under Limited wars occupied, never an outpost or your city', async () => {
  const { city, view, show } = await egypt();
  const rival = view.players.find((p) => p.team !== view.team)!;
  Object.assign(city, { occupied_from: rival.id });
  city.detail!.disposition = 'Occupied';
  show();
  expect(container.textContent).toContain('Occupied city · 2 population');
  expect(container.textContent).not.toMatch(/outpost|Your c/i);
  expect(container.querySelector('[data-testid="occupied-city-card"]')!.textContent).toContain('Settle it at Peace');
  const tired = { total: 0, turns: 0, units: 0, cities: 0 };
  view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy: rival.team, mine: tired, theirs: tired, impose: true, cities: [] }] };
  show();
  expect(container.querySelector('[data-testid="occupied-city-card"]')!.textContent).toContain('Impose Peace');
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="occupied-city-card"] button')!.click());
  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'deal', team: rival.team, kind: 'Peace' });
});
