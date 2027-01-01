// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { cityRows } from '../citiesOverview';
import type { Order, PlayerView } from '../types';
import { CitiesOverview } from './CitiesOverview';
import { idleCitiesNeedingProduction } from './forecastWarnings';
import { stockRow } from '../test/stockFixture';

let host: HTMLDivElement;
let root: Root;
let map: HTMLCanvasElement;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  localStorage.removeItem('legatum.cities-sort.v1');
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  map = document.body.appendChild(document.createElement('canvas'));
  map.dataset.gameMap = '';
  map.tabIndex = 0;
});

afterEach(() => {
  act(() => root.unmount());
  host.remove(); map.remove(); vi.unstubAllGlobals();
});

async function citiesView(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  // The opening capital is ready for production on turn 1.
  const view = structuredClone(client.view(0));
  const first = view.cities.find((city) => city.owner === view.me)!;
  // These copies give the table several real city rows without depending on the map seed.
  const second = structuredClone(first); second.id = first.id + 100; second.name = 'Second city'; second.population = 3;
  const third = structuredClone(first); third.id = first.id + 200; third.name = 'Third city'; third.population = 2;
  for (const city of [second, third]) {
    city.detail!.options = structuredClone(first.detail!.options);
    city.detail!.unavailable = structuredClone(first.detail!.unavailable);
  }
  view.cities.push(second, third);
  // Deliberately distinct values make the sort direction visible and deterministic.
  first.detail!.yields.total.production = 2;
  second.detail!.yields.total.production = 8;
  third.detail!.yields.total.production = 5;
  return view;
}

async function openOverview(view?: PlayerView) {
  const v = view ?? await citiesView();
  useGame.setState({ views: [v], humans: [v.me], seat: 0, orders: [[]], citiesOpen: true });
  act(() => root.render(<CitiesOverview />));
  return v;
}

it('labels an idle colony and keeps its development automatic', async () => {
  const view = await citiesView();
  const colony = view.cities.find(c => c.name === 'Second city')!;
  colony.detail!.colony = true;
  colony.detail!.producing = null;
  await openOverview(view);
  expect(host.querySelector('[data-testid="city-province-wait"]')?.textContent).toBe('ColonyAutomatic development');
});

it('groups cities by who runs them, sets a province’s focus, and offers no Automate', async () => {
  const view = await citiesView(), [first, second, third] = view.cities.filter((c) => c.owner === view.me);
  second!.detail!.province = 3;
  view.provinces = { hand_run: [first!.id, third!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [second!.id] }], next_name: null, replacements: [second!.id], offer: false };
  await openOverview(view);
  const text = host.textContent!;
  expect(text.indexOf('Run by you')).toBeLessThan(text.indexOf('Bihar'));
  expect(text).not.toContain('Automate');
  const focus = host.querySelector('[data-testid="province-focus"]')!;
  expect(focus.querySelector('[aria-checked="true"]')!.textContent).toBe('Food');
  act(() => [...focus.querySelectorAll('button')].find((b) => b.textContent === 'Gold')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceFocus', province: 3, focus: 'Gold' }]);
  // The offer was turned down: the choice still stands here.
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="replacement"] button')!.click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RunByHand', city: second!.id });
  expect(host.querySelector('[data-testid="run-by-hand-chosen"]')!.textContent).toContain('Second city');
});

it('undoes one of two cities taken in a turn, not both', async () => {
  const view = await citiesView(), [first, second, third] = view.cities.filter((c) => c.owner === view.me);
  second!.detail!.province = third!.detail!.province = 3;
  view.provinces = { hand_run: [first!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [second!.id, third!.id] }], next_name: null, replacements: [second!.id, third!.id], offer: false };
  const take = (id: number): Order => ({ type: 'RunByHand', city: id });
  await openOverview(view);
  act(() => useGame.setState({ orders: [[take(second!.id), take(third!.id)]] }));
  const chosen = () => [...host.querySelectorAll('[data-testid="run-by-hand-chosen"]')];
  expect(chosen().map((p) => p.querySelector('b')!.textContent)).toEqual(['Second city', 'Third city']);
  act(() => chosen()[1]!.querySelector('button')!.click());
  expect(useGame.getState().orders[0]).toEqual([take(second!.id)]);
  expect(chosen()).toHaveLength(1);
});

it.each([['Inca', ['Balanced', 'Food', 'Industry', 'Science']], ['Egypt', ['Balanced', 'Food', 'Gold', 'Science']]] as const)('offers %s only what its governors can put first', async (faction, offered) => {
  const view = await citiesView(), mine = view.cities.filter((c) => c.owner === view.me);
  view.players.find((p) => p.id === view.me)!.faction = faction;
  view.provinces = { hand_run: [], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [mine[1]!.id] }], next_name: null, replacements: [], offer: false };
  await openOverview(view);
  expect([...host.querySelectorAll('[data-testid="province-focus"] button')].map((b) => b.textContent)).toEqual(offered);
});

it.each([
  ['a governor’s project, which ends', { kind: 'Project', project: 'Gold' }, 'Idle', ['Second city']],
  ['a building, which goes on', { kind: 'Building', building: 'Granary' }, 'Granary', []],
] as const)('calls a city yours once you run it, and Undo gives it back: %s', async (_, producing, shown, asks) => {
  const view = await citiesView(), [first, second, third] = view.cities.filter((c) => c.owner === view.me);
  for (const c of [first!, third!]) c.detail!.producing = { kind: 'Unit', unit: 'Spearman' };
  const d = second!.detail!;
  Object.assign(d, { province: 3, governed: true, producing, governor_next: { kind: 'Building', building: 'Library' }, normal_speed: { yields: d.yields, turns: 9 }, turns_to_complete: 8, production_cost: 60, resistance: 0 });
  second!.occupation_lock = null;
  view.provinces = { hand_run: [first!.id, third!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [second!.id] }], next_name: null, replacements: [second!.id], offer: false };
  await openOverview(view);
  const row = () => host.querySelector(`[data-testid="city-row"][data-city="${second!.id}"]`)!.textContent!;
  const waiting = () => idleCitiesNeedingProduction(view, useGame.getState().orders[0]!).map((c) => c.name);
  const before = row();
  expect(before).toContain('governor, +10%');
  expect(waiting()).toEqual([]);
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="replacement"] button')!.click());
  expect(row()).toContain(shown);
  expect(row()).not.toContain('governor');
  expect(waiting()).toEqual(asks);
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="run-by-hand-chosen"] button')!.click());
  expect(row()).toBe(before);
  expect(waiting()).toEqual([]);
});

it('stops calling an idle city idle once it joins a province this turn', async () => {
  const view = await citiesView(), city = view.cities.find((c) => c.owner === view.me)!;
  city.detail!.producing = null;
  city.detail!.production_queue = [];
  const idle = (orders: Order[]) => cityRows(view, orders).find((r) => r.id === city.id)!.idle;
  expect(idle([])).toBe(true);
  expect(idle([{ type: 'JoinProvince', city: city.id }])).toBe(false);
});

it('names what waits in an empty city, and counts it as idle only while it can\'t start (#5098)', async () => {
  const view = await citiesView(), city = view.cities.find((c) => c.owner === view.me)!;
  const spearman = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  Object.assign(city.detail!, { producing: null, production_queue: [spearman.item] });
  const shown = () => {
    act(() => useGame.setState({ views: [{ ...view }], orders: [[]], errors: [[]], humans: [0], seat: 0, citiesOpen: true }));
    act(() => root.render(<CitiesOverview />));
    const row = host.querySelector<HTMLElement>(`[data-testid="city-row"][data-city="${city.id}"]`)!;
    return { says: row.querySelector('.co-buildcell')!.textContent, idle: row.classList.contains('idle'), red: !!row.querySelector('.co-buildcell .co-sub.bad'), count: host.querySelector('[data-testid="cities-count"]')!.textContent!.split(' · ')[1] ?? null };
  };
  expect(shown()).toEqual({ says: 'Spearmanstarts when the turn ends', idle: false, red: false, count: '2 need a build' });
  spearman.resource_blocker = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';
  expect(shown()).toEqual({ says: 'Spearmanwaiting for Iron', idle: true, red: true, count: '3 need a build' });
  city.detail!.production_queue = [];
  expect(shown()).toEqual({ says: '!Idlechoose what it builds', idle: true, red: false, count: '3 need a build' });
});

const rowIds = () => [...host.querySelectorAll<HTMLElement>('[data-testid="city-row"]')].map((row) => Number(row.dataset.city));

it('sorts a column ascending and reverses it on the next click', async () => {
  await openOverview();
  const city = [...host.querySelectorAll<HTMLButtonElement>('.co-sort')].find((button) => button.textContent?.includes('City'))!;
  act(() => city.click());
  const ascending = rowIds();
  expect(ascending).toHaveLength(3);
  const names = ascending.map((id) => host.querySelector(`[data-city="${id}"] .co-city`)!.textContent!);
  expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, undefined, { numeric: true })));
  act(() => city.click());
  expect(rowIds()).toEqual([...ascending].reverse());
});

it('selects and focuses a city, then closes the overview', async () => {
  const view = await openOverview();
  const target = view.cities.find((city) => city.name === 'Second city')!;
  act(() => host.querySelector<HTMLElement>(`tr[data-city="${target.id}"]`)!.click());
  await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  expect(useGame.getState()).toMatchObject({ citiesOpen: false, selection: { kind: 'city', id: target.id } });
  expect(document.activeElement).toBe(map);
});

it('keeps the other rows in order after a production choice', async () => {
  const view = await openOverview();
  const idsBefore = rowIds();
  const targetId = idsBefore[1];
  const city = view.cities.find((entry) => entry.id === targetId)!;
  const item = city.detail!.options.find((option) => option.item.kind === 'Building')!.item;
  act(() => useGame.getState().editOrders((orders) => [...orders, { type: 'SetProduction', city: targetId, item }]));
  // A pending choice changes the table's build column, but ties remain name-stable.
  const after = rowIds();
  expect(after).toContain(targetId);
  expect(after.filter((id) => id !== targetId)).toEqual(idsBefore.filter((id) => id !== targetId));
});

it('shows only owned ground units and aircraft, sorts health and centers the chosen unit', async () => {
  const view = await openOverview();
  act(() => [...host.querySelectorAll<HTMLButtonElement>('.co-tabs button')].find((b) => b.textContent === 'Army')!.click());
  expect(host.querySelectorAll('[data-testid="army-row"]').length).toBe(view.units.filter((u) => u.owner === view.me).length + (view.aircraft ?? []).filter((u) => u.owner === view.me).length);
  const unit = view.units.find((u) => u.owner === view.me)!;
  act(() => host.querySelector<HTMLButtonElement>(`[data-unit="${unit.id}"] .co-city`)!.click());
  expect(useGame.getState()).toMatchObject({ citiesOpen: false, selection: { kind: 'unit', id: unit.id } });
});

it('reserves upgrade spending across units, keeps queued actions and disables observer orders', async () => {
  const view = await citiesView();
  view.research.known.push('Mathematics');
  const city = view.cities.find((c) => c.owner === view.me)!;
  const template = view.units.find((u) => u.owner === view.me)!;
  view.units = [1, 2].map((id) => ({ ...template, id, owner: view.me, kind: 'Spearman', pos: city.pos,
    upgrade_to: 'Phalangite', upgrade_cost: 80, upgrade_breakdown: { total: 80, parts: [['Base upgrade Gold', 80]] } }));
  view.economy.gold = 100;
  await openOverview(view);
  act(() => [...host.querySelectorAll<HTMLButtonElement>('.co-tabs button')].find((b) => b.textContent === 'Army')!.click());
  const upgrades = () => [...host.querySelectorAll<HTMLButtonElement>('.army-upgrades button')];
  expect(upgrades()[0].disabled).toBe(false);
  act(() => upgrades()[0].click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'UpgradeUnit', unit: 1 });
  expect(upgrades()[1].disabled).toBe(true);
  expect(host.textContent).toContain('Upgrade queued');
  act(() => useGame.setState({ orders: [[]], humans: [] }));
  expect(upgrades().every((b) => b.disabled)).toBe(true);
  expect(host.textContent).toContain('Observation only');
});

it('keeps aircraft upgrade choices separate and charges nothing more for the Oil they already cost', async () => {
  const view = await citiesView();
  view.economy.gold = 1000;
  view.stockpiles = [stockRow('Oil', 0), stockRow('Silicon', 10)];
  view.aircraft = [{ id: 900, owner: view.me, kind: 'Biplane', city: view.cities[0].id, hp: 100,
    upgrade_options: [{ via: 'Fighter', to: 'Fighter', cost: 100 }, { via: 'Bomber', to: 'Bomber', cost: 120 }] }];
  await openOverview(view);
  act(() => [...host.querySelectorAll<HTMLButtonElement>('.co-tabs button')].find((b) => b.textContent === 'Army')!.click());
  const row = host.querySelector('[data-unit="900"]')!;
  const buttons = [...row.querySelectorAll<HTMLButtonElement>('.army-upgrades button')];
  expect(buttons.map((b) => b.textContent)).toEqual(['Upgrade to Fighter', 'Upgrade to Bomber']);
  // The Biplane already paid its Oil, so neither choice costs more.
  expect(buttons.every((b) => !b.disabled)).toBe(true);
  act(() => row.querySelectorAll<HTMLButtonElement>('.army-upgrades button')[1].click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'UpgradeAircraft', plane: 900, to: 'Bomber' });
});

it('hides the Gold column in Cities and shows Free upgrades in Army for moneyless Inca', async () => {
  const view = await citiesView();
  view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p));
  view.research.known.push('Mathematics');
  const city = view.cities.find((c) => c.owner === view.me)!;
  const template = view.units.find((u) => u.owner === view.me)!;
  view.units = [{ ...template, id: 7, owner: view.me, kind: 'Spearman', pos: city.pos, upgrade_to: 'Phalangite', upgrade_cost: 0, upgrade_breakdown: null }];
  await openOverview(view);
  expect(host.querySelector('[data-sort="gold"]')).toBeNull();
  const headerCount = host.querySelectorAll('.co-table thead th').length;
  const firstRowCells = host.querySelectorAll('[data-testid="city-row"]:first-child > *').length;
  expect(firstRowCells).toBe(headerCount);
  act(() => [...host.querySelectorAll<HTMLButtonElement>('.co-tabs button')].find((b) => b.textContent === 'Army')!.click());
  expect(host.querySelector('.army-upgrades')!.textContent).toContain('Free');
  expect(host.querySelector('.army-upgrades')!.textContent).not.toContain('0 Gold');
});

it('shows a Gold project as ongoing with its per-turn result, never stalled or a /0 fraction', async () => {
  const view = await citiesView();
  const city = view.cities.find((c) => c.name === 'Second city')!;
  const d = city.detail!;
  d.producing = { kind: 'Project', project: 'Gold' };
  d.production_stored = 11; d.production_cost = null; d.turns_to_complete = null;
  await openOverview(view);
  const cell = host.querySelector(`[data-city="${city.id}"] [data-testid="city-build"]`)!;
  expect(cell.textContent).toContain('Gold project');
  expect(cell.textContent).toContain('ongoing');
  expect(cell.textContent).toMatch(/\+\d+ Gold\/turn/);
  expect(cell.textContent).not.toMatch(/stalled|\/0/);
  expect(cell.querySelector('[role="progressbar"]')).toBeNull();
});

it('shows Grow with a queued item as growing once, then naming the next build', async () => {
  const view = await citiesView();
  const city = view.cities.find((c) => c.name === 'Second city')!;
  const d = city.detail!;
  d.producing = { kind: 'Project', project: 'Grow' };
  d.production_queue = [{ kind: 'Unit', unit: 'Scout' }];
  d.production_stored = 0; d.production_cost = null; d.turns_to_complete = null;
  d.food_stored = 0; d.growth_threshold = 10;
  d.yields = { ...d.yields, total: { ...d.yields.total, food: 2 * city.population + 5 } };
  await openOverview(view);
  const cell = host.querySelector(`[data-city="${city.id}"] [data-testid="city-build"]`)!;
  expect(cell.textContent).toContain('grow once');
  expect(cell.textContent).not.toContain('ongoing');
  expect(cell.textContent).toContain('Grows in 2 turns, then Scout');
});
