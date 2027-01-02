// @vitest-environment happy-dom
// What a city's row says it builds.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { cityRows } from '../citiesOverview';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import type { CityView, Order, PlayerView } from '../types';
import { BuildCell } from './CityBuildCell';
import { idleCitiesNeedingProduction } from './forecastWarnings';

let host: HTMLDivElement, root: Root, view: PlayerView, city: CityView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = structuredClone(client.view(0));
  city = view.cities.find((c) => c.owner === view.me)!;
  useGame.setState({ views: [view], humans: [view.me], seat: 0, orders: [[]] });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });
const row = (orders: Order[] = []) => cityRows(view, orders).find((r) => r.id === city.id)!;
const says = (orders: Order[] = []) => { act(() => root.render(<BuildCell row={row(orders)} faction="India" />)); return host.textContent!; };

it('labels an idle colony and keeps its development automatic', () => {
  Object.assign(city.detail!, { colony: true, producing: null });
  expect(says()).toBe('ColonyAutomatic development');
});

it('names what waits in an empty city, and calls it idle only while it can’t start (#5098)', () => {
  const spearman = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  Object.assign(city.detail!, { producing: null, production_queue: [spearman.item] });
  const shown = () => ({ says: says(), idle: row().idle, red: !!host.querySelector('.co-sub.bad') });
  expect(shown()).toEqual({ says: 'Spearmanstarts when the turn ends', idle: false, red: false });
  spearman.resource_blocker = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';
  expect(shown()).toEqual({ says: 'Spearmanwaiting for Iron', idle: true, red: true });
  city.detail!.production_queue = [];
  expect(shown()).toEqual({ says: '!Idlechoose what it builds', idle: true, red: false });
});

it('shows a Gold project as ongoing with its per-turn result, never stalled or a /0 fraction', () => {
  Object.assign(city.detail!, { producing: { kind: 'Project', project: 'Gold' }, production_stored: 11, production_cost: null, turns_to_complete: null });
  expect(says()).toMatch(/Gold project.*ongoing.*\+\d+ Gold\/turn/);
  expect(says()).not.toMatch(/stalled|\/0/);
  expect(host.querySelector('[role="progressbar"]')).toBeNull();
});

it('shows Grow with a queued item as growing once, then naming the next build', () => {
  const d = city.detail!;
  Object.assign(d, { producing: { kind: 'Project', project: 'Grow' }, production_queue: [{ kind: 'Unit', unit: 'Scout' }], production_stored: 0, production_cost: null, turns_to_complete: null, food_stored: 0, growth_threshold: 10 });
  d.yields = { ...d.yields, total: { ...d.yields.total, food: 2 * city.population + 5 } };
  expect(says()).toContain('grow once');
  expect(says()).not.toContain('ongoing');
  expect(says()).toContain('Grows in 2 turns, then Scout');
});

it.each([
  ['a governor’s project, which ends', { kind: 'Project', project: 'Gold' }, 'Idle', true],
  ['a building, which goes on', { kind: 'Building', building: 'Granary' }, 'Granary', false],
] as const)('calls a city yours once you run it: %s', (_, producing, shown, asks) => {
  const d = city.detail!;
  Object.assign(d, { province: 3, governed: true, producing, governor_next: { kind: 'Building', building: 'Library' }, normal_speed: { yields: d.yields, turns: 9 }, turns_to_complete: 8, production_cost: 60, resistance: 0 });
  city.occupation_lock = null;
  view.provinces = { hand_run: [], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [city.id] }], next_name: null, replacements: [city.id], offer: false } as PlayerView['provinces'];
  const waits = (orders: Order[]) => idleCitiesNeedingProduction(view, orders).some((c) => c.id === city.id);
  expect(says()).toContain('governor, +10%');
  expect(waits([])).toBe(false);
  const mine: Order[] = [{ type: 'RunByHand', city: city.id }];
  expect(says(mine)).toContain(shown);
  expect(says(mine)).not.toContain('governor');
  expect(waits(mine)).toBe(asks);
});

it('stops calling an idle city idle once it joins a province this turn', () => {
  Object.assign(city.detail!, { producing: null, production_queue: [] });
  expect(row().idle).toBe(true);
  expect(row([{ type: 'JoinProvince', city: city.id }]).idle).toBe(false);
});
