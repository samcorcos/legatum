// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../../store';
import { FixtureClient } from '../../test/fixtureEngine';
import type { ProductionItem, ProductionOption } from '../../types';
import { BuildDetail } from './BuildDetail';
import { buildCards } from './cityCards';
import type { CityOrders } from './useCityOrders';

let container: HTMLElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

it('Walls work under attack can be built or queued, and says it cannot finish yet; a build short of supply cannot start (#2650)', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === 0)!;
  const d = city.detail!;
  const walls: ProductionItem = { kind: 'Building', building: 'UpgradeWalls' };
  const option: ProductionOption = { ...d.options[0]!, item: walls, cost: 240, turns: 13, resource_blocker: null };
  d.options = [option];
  Object.assign(d, { walls_blocked: true, producing: null, production_queue: [] });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  const build = vi.fn();
  const show = () => {
    const card = buildCards({ view, city, orders: [] }, null).find((c) => c.key === 'b:UpgradeWalls')!;
    const orders = { producing: d.producing, queue: [], full: false, build } as unknown as CityOrders;
    act(() => root.render(<BuildDetail card={card} city={city} view={view} act={orders} onBack={() => {}} />));
  };
  const button = (id: string) => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!;
  show();
  expect(container.querySelector('[data-testid="build-why"]')!.textContent).toContain("Can't finish under attack");
  expect([button('build-now').disabled, button('build-queue').disabled]).toEqual([false, false]);
  act(() => button('build-now').click());
  expect(build).toHaveBeenCalledWith(walls);

  // The reason is red on the one being built too, as it is before it starts.
  const why = () => { const p = container.querySelector('[data-testid="build-why"]')!; return [p.textContent!.includes("Can't finish under attack"), p.classList.contains('bad')]; };
  expect(why()).toEqual([true, true]);
  d.producing = walls;
  show();
  expect([button('build-now').textContent, ...why()]).toEqual(['Building', true, true]);
  d.producing = null;

  option.resource_blocker = 'Needs 10 Iron: you have 0. Bring an Iron deposit inside your borders.';
  show();
  expect([button('build-now').disabled, button('build-queue').disabled]).toEqual([true, true]);
});
