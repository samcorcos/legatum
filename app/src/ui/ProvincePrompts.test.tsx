// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { FORGE } from '../provinces';
import { FixtureClient } from '../test/fixtureEngine';
import type { CityView, PlayerView, ProductionItem } from '../types';
import { ProvincePrompts } from './ProvincePrompts';

const LIBRARY: ProductionItem = { kind: 'Building', building: 'Library' };
let host: HTMLDivElement, root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

/** Two province cities that each ask for a Forge, with one Iron to spare. */
async function show(change: (view: PlayerView, a: CityView, b: CityView) => void = () => {}) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Rome', 'India', 'Ada', 'Bo'));
  const view = structuredClone(client.view(0));
  const base = view.cities.find((c) => c.owner === view.me)!;
  const option = { ...structuredClone(base.detail!.options[0]!), item: FORGE, turns: 12, supply_need: 'Iron' as const, supply_needs: ['Iron' as const], resource_blocker: null };
  const make = (id: number, name: string): CityView => ({ ...structuredClone(base), id, name, is_capital: false,
    detail: { ...structuredClone(base.detail!), producing: LIBRARY, production_queue: [], governed: true, province: 1, asks_forge: true, options: [option] } });
  const a = make(501, 'Lugdunum'), b = make(502, 'Vienna');
  view.cities.push(a, b);
  view.supply = [{ resource: 'Iron', revealed: true, revealed_by: null, supplied: { total: 1, parts: [] }, used: { total: 0, parts: [] }, spare: 1, idle: [], deposits: [] } as never];
  view.rule_experiments = { ...view.rule_experiments, provinces: true };
  view.provinces = { hand_run: [base.id], provinces: [{ id: 1, name: 'Gallia Narbonensis', focus: 'Balanced', cities: [501, 502] }], next_name: null, replacements: [], offer: false };
  change(view, a, b);
  // No engine behind the store: these cities are not in its game, so it would refuse their orders.
  useGame.setState({ client: null, views: [view], humans: [view.me], seat: 0, orders: [[]], errors: [[]], screen: 'game' });
  act(() => root.render(<ProvincePrompts />));
  return view;
}
const orders = () => useGame.getState().orders[0];
const button = (label: string) => host.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)!;

it('lists every city that asks, and a yes puts the Forge first without ordering the governor’s build', async () => {
  await show();
  expect(host.querySelectorAll('[data-testid="forge-ask"]')).toHaveLength(2);
  expect(host.textContent).toContain('Gallia Narbonensis');
  act(() => button('Build a Forge in Lugdunum').click());
  expect(orders()).toEqual([{ type: 'SetProductionQueue', city: 501, queue: [FORGE] }]);
  // The one Iron is spoken for: the other city says so.
  expect(button('Build a Forge in Vienna').disabled).toBe(true);
  expect(host.querySelector('[data-city="502"] .pv-ask-why')!.textContent).toContain('Iron');
});

it('puts the Forge behind a build the player chose', async () => {
  await show((_, a) => { a.detail!.governed = false; });
  act(() => button('Build a Forge in Lugdunum').click());
  expect(orders()).toEqual([{ type: 'SetProductionQueue', city: 501, queue: [LIBRARY, FORGE] }]);
});

it('takes a no, and goes once every city is answered', async () => {
  await show();
  for (const city of ['Lugdunum', 'Vienna']) act(() => button(`No Forge in ${city}`).click());
  expect(orders()).toEqual([{ type: 'DeclineForge', city: 501 }, { type: 'DeclineForge', city: 502 }]);
  expect(host.querySelector('[data-testid="province-prompts"]')).toBeNull();
});

it('offers the largest neighbours in the core’s order, and a no turns the offer down', async () => {
  await show((view, a, b) => {
    a.detail!.asks_forge = false; b.detail!.asks_forge = false;
    view.provinces = { ...view.provinces!, offer: true, replacements: [502, 501] };
  });
  expect([...host.querySelectorAll<HTMLElement>('[data-testid="replacement"]')].map((r) => r.dataset.city)).toEqual(['502', '501']);
  act(() => [...host.querySelectorAll('button')].find((b) => b.textContent!.startsWith('No, leave'))!.click());
  expect(orders()).toEqual([{ type: 'RunByHand', city: null }]);
  expect(host.querySelector('[data-testid="province-prompts"]')).toBeNull();
});
