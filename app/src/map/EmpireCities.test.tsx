// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { needyCities, sectionColumns, sectionGroups } from '../empireCities';
import type { CityAlarm } from '../siege';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import type { Order, PlayerView } from '../types';
import { useEmpire } from './empire';
import { EmpireCities } from './EmpireCities';
import { inCities, showCities, toggleCities, useEmpirePanel } from './empirePanelShown';

let root: Root, host: HTMLDivElement, view: PlayerView;
const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
const mine = () => view.cities.filter((c) => c.owner === view.me);
const ids = () => [...host.querySelectorAll<HTMLElement>('[data-testid="empire-city"]')].map((r) => Number(r.dataset.city));
const row = (id: number) => host.querySelector<HTMLElement>(`[data-city="${id}"]`)!;
const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent!.trim() === text)!;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  localStorage.removeItem('legatum.cities-sort.v1');
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = structuredClone(client.view(0));
  const first = mine()[0]!;
  first.detail!.producing = { ...spearman };
  for (let i = 1; i < 25; i++) view.cities.push({ ...structuredClone(first), id: first.id + 100 * i, name: `City ${i}`, is_capital: false, population: i });
  mine().forEach((c, i) => { c.detail!.yields.total.production = i; });
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'game', client, views: [view], humans: [view.me], seat: 0, orders: [[]], errors: [[]] });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useEmpire.setState({ empire: false });
  useEmpirePanel.setState({ shown: false, section: 'Overview', wide: false });
  vi.unstubAllGlobals();
});
const draw = () => act(() => root.render(<EmpireCities view={view} />));

it('lists cities that build nothing or lack a material first, whatever the order', () => {
  const [, idle, waits] = mine();
  Object.assign(idle!.detail!, { producing: null, production_queue: [] });
  const option = waits!.detail!.options[0]!;
  option.resource_blocker = 'Needs 20 Niter: you have 12.';
  Object.assign(waits!.detail!, { producing: null, production_queue: [option.item] });
  draw();
  expect(ids()).toHaveLength(25);
  expect(ids().slice(0, 2).sort((a, b) => a - b)).toEqual([idle!.id, waits!.id]);
  expect(row(idle!.id).textContent).toContain('Nothing');
  expect(row(waits!.id).textContent).toContain('8 Niter short');
  expect(host.querySelectorAll('.needs')).toHaveLength(needyCities(view, [], []));
  act(() => button('City').click());
  expect(new Set(ids().slice(0, 2))).toEqual(new Set([idle!.id, waits!.id]));
  const rest = ids().slice(2).map((id) => view.cities.find((c) => c.id === id)!.name);
  expect(rest).toEqual([...rest].sort((a, b) => a.localeCompare(b, undefined, { numeric: true })));
});

it('puts a city an enemy can take before those that build nothing, with its own mark', () => {
  const [, idle, taken, calm] = mine(), d = (c: typeof idle) => c!;
  Object.assign(d(idle).detail!, { producing: null, production_queue: [] });
  const alarm = (cityId: number, level: string) => ({ kind: 'attack', cityId, forecast: { level, text: 'May fall in about 4 turns' } }) as unknown as CityAlarm;
  const groups = sectionGroups(view, [], [], [alarm(taken!.id, 'holding'), alarm(calm!.id, 'quiet')], { key: 'name', dir: 'asc' });
  expect(groups[0]!.rows.map((r) => [r.id, r.need!.text])).toEqual([[taken!.id, 'Under attack'], [idle!.id, 'Nothing']]);
  // The most endangered city leads, whatever the table is sorted by.
  for (const two of [[taken!, calm!], [calm!, taken!]]) expect(sectionGroups(view, [], [], two.map((c) => alarm(c.id, 'holding')), { key: 'name', dir: 'asc' })[0]!.rows.map((r) => r.id)).toEqual([...two.map((c) => c.id), idle!.id]);
});

it('keeps a governor’s question about a Forge in the top group until it is answered', () => {
  const city = mine()[4]!, forge = { kind: 'Building', building: 'Forge' } as const;
  view.provinces = { hand_run: [], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [city.id] }], next_name: null, replacements: [], offer: false } as PlayerView['provinces'];
  Object.assign(city.detail!, { province: 3, asks_forge: true, options: [{ ...city.detail!.options[0]!, item: forge, resource_blocker: null }] });
  const first = (orders: Order[]) => { const g = sectionGroups(view, orders, [], [], { key: 'name', dir: 'asc' })[0]!; return g.key === 'first' ? g.rows.map((r) => r.need!.text) : []; };
  expect(first([])).toEqual(['Forge?']);
  expect(first([{ type: 'DeclineForge', city: city.id } as Order])).toEqual([]);
});

it('opens the city’s own panel beside the map, and keeps the list', () => {
  useEmpire.setState({ empire: true });
  draw();
  const before = useGame.getState().focus, id = mine()[3]!.id;
  act(() => row(id).click());
  expect(useGame.getState().selection).toEqual({ kind: 'city', id });
  expect(useGame.getState().focus).toBe(before);
  expect(row(id).className).toContain('open');
});

it('groups a province’s cities, sets what it puts first, and marks a city on the move', () => {
  const [a, b, c] = mine(), rest = mine().slice(3).map((x) => x.id);
  for (const x of mine().slice(2)) x.detail!.province = 3;
  view.provinces = { hand_run: [a!.id, b!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [c!.id, ...rest] }], next_name: null, replacements: [], offer: false, free_choice: true } as PlayerView['provinces'];
  Object.assign(c!.detail!, { producing: null, production_queue: [c!.detail!.options[0]!.item] });
  c!.detail!.options[0]!.resource_blocker = 'Needs 20 Niter: you have 12.';
  draw();
  // It stands first, and says which province it is in.
  expect(ids()[0]).toBe(c!.id);
  expect(row(c!.id).querySelector('button')!.title).toContain('in Bihar');
  expect(host.textContent).toContain('23 cities, 1 above');
  act(() => button('Food first').click());
  act(() => button('Gold').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceFocus', province: 3, focus: 'Gold' }]);
  act(() => useGame.setState({ orders: [[{ type: 'JoinProvince', city: a!.id }, { type: 'RunByHand', city: rest[0]! }] as Order[]] }));
  expect(row(a!.id).textContent).toContain('Joins a province');
  expect(row(rest[0]!).textContent).toContain('Yours next turn');
});

it('gives a free place among your own cities to a province city, and takes it back', () => {
  const [a, b] = mine();
  for (const x of mine().slice(1)) x.detail!.province = 3;
  view.provinces = { hand_run: [a!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: mine().slice(1).map((x) => x.id) }], next_name: null, replacements: [b!.id], offer: false } as PlayerView['provinces'];
  draw();
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="replacement"] button')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RunByHand', city: b!.id }]);
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="run-by-hand-chosen"] button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('always shows the column the table is sorted by', () => {
  expect(sectionColumns(false, 'production', false)).toEqual(['name', 'population', 'production', 'gold', 'build']);
  expect(sectionColumns(false, 'food', false)).toEqual(['name', 'population', 'production', 'food', 'build']);
  expect(sectionColumns(true, 'food', false)).toHaveLength(8);
  for (const wide of [true, false]) expect(sectionColumns(wide, 'production', true)).not.toContain('gold');
});

it('opens the section in the Empire view, and the window on the close map', () => {
  toggleCities();
  expect(useGame.getState().citiesOpen).toBe(true);
  toggleCities();
  expect(useGame.getState().citiesOpen).toBe(false);
  useEmpire.setState({ empire: true });
  showCities();
  expect([inCities(), useGame.getState().citiesOpen]).toEqual([true, false]);
  toggleCities();
  expect(inCities()).toBe(false);
});
