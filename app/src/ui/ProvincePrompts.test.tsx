// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { FORGE } from '../provinces';
import { FixtureClient } from '../test/fixtureEngine';
import { stockRow } from '../test/stockFixture';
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

/** Two province cities; `asks`: each asks for a Forge, with Iron for both. */
async function show(asks: boolean, change: (view: PlayerView) => void) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Rome', 'India', 'Ada', 'Bo'));
  const view = structuredClone(client.view(0));
  const base = view.cities.find((c) => c.owner === view.me)!;
  const option = { ...structuredClone(base.detail!.options[0]!), item: FORGE, turns: 12, supply_need: 'Iron' as const, supply_needs: [{ kind: 'Iron' as const, amount: 50 }], resource_blocker: null };
  const make = (id: number, name: string): CityView => ({ ...structuredClone(base), id, name, is_capital: false,
    detail: { ...structuredClone(base.detail!), producing: LIBRARY, production_queue: [], governed: true, province: 1, asks_forge: asks, options: [option] } });
  const a = make(501, 'Lugdunum'), b = make(502, 'Vienna');
  view.cities.push(a, b);
  view.stockpiles = [stockRow('Iron', 100)];
  view.rule_experiments = { ...view.rule_experiments, provinces: true };
  view.provinces = { hand_run: [base.id], provinces: [{ id: 1, name: 'Gallia Narbonensis', focus: 'Balanced', cities: [501, 502] }], next_name: null, replacements: [], offer: false };
  change(view);
  // No engine behind the store: these cities are not in its game, so it would refuse their orders.
  useGame.setState({ client: null, views: [view], humans: [view.me], seat: 0, orders: [[]], errors: [[]], screen: 'game' });
  act(() => root.render(<ProvincePrompts />));
  return view;
}
const orders = () => useGame.getState().orders[0];

it('offers the largest neighbours in the core’s order, and a no turns the offer down', async () => {
  await show(false, (view) => {
    view.provinces = { ...view.provinces!, offer: true, replacements: [502, 501] };
  });
  expect([...host.querySelectorAll<HTMLElement>('[data-testid="replacement"]')].map((r) => r.dataset.city)).toEqual(['502', '501']);
  act(() => [...host.querySelectorAll('button')].find((b) => b.textContent!.startsWith('No, leave'))!.click());
  expect(orders()).toEqual([{ type: 'RunByHand', city: null }]);
  expect(host.querySelector('[data-testid="run-by-hand-offer"]')).toBeNull();
});

it('waits until the governors’ questions have been opened or answered', async () => {
  await show(true, (view) => { view.provinces = { ...view.provinces!, offer: true, replacements: [502, 501] }; });
  const card = () => host.querySelector('[data-testid="run-by-hand-offer"]');
  expect(card()).toBeNull();
  act(() => useGame.setState({ forgeAsked: { [useGame.getState().views![0]!.me]: [501, 502] } }));
  expect(card()).not.toBeNull();
  // An open question still comes first.
  act(() => useGame.setState({ selection: { kind: 'city', id: 501 } }));
  expect(card()).toBeNull();
});
