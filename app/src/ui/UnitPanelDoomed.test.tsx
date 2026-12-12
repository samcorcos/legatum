// @vitest-environment happy-dom
// A unit that walled-city fire is sure to destroy this turn (#1632): no order can save it, so it is
// not waiting for orders and its card leads with the red city-fire line alone. Lethal fire is computed
// by the WASM core (cityFireRoute.wasm.test.ts); a switch stands in for it here.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
const fire = vi.hoisted(() => ({ unit: -1 }));
const LINE = 'Agra destroys this unit before anyone moves (−5 health).';
vi.mock('../cityFire', async (importOriginal) => {
  const m = await importOriginal<typeof import('../cityFire')>();
  return {
    ...m,
    cityFireIsLethal: (...a: Parameters<typeof m.cityFireIsLethal>) => a[1].id === fire.unit || m.cityFireIsLethal(...a),
    unitCityFireText: (...a: Parameters<typeof m.unitCityFireText>) => a[1].id === fire.unit ? LINE : m.unitCityFireText(...a),
  };
});
import { UnitPanel } from './UnitPanel';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { nextUnitNeedingOrders, unitsNeedingOrders } from '../orders';
import type { PlayerView } from '../types';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  fire.unit = -1;
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

async function game() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  unit.hp = 5;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  return { view, unit };
}

it('a doomed unit is not waiting for orders and is never the next decision', async () => {
  const { view, unit } = await game();
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toContain(unit.id);
  fire.unit = unit.id;
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).not.toContain(unit.id);
  expect(nextUnitNeedingOrders(view, [], null)?.id).not.toBe(unit.id);
});

it('a doomed unit card leads with the city-fire line and offers no orders', async () => {
  const { view, unit } = await game();
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('Needs orders');
  expect(container.textContent).toContain('Skip this turn');
  fire.unit = unit.id;
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} />));
  const line = container.querySelector('[data-testid="unit-city-fire"]')!;
  expect(line.textContent).toContain(LINE);
  expect(line.getAttribute('role')).toBe('alert');
  expect(container.textContent).not.toContain('Needs orders');
  for (const label of ['Move', 'Heal', 'Fortify', 'Sleep', 'Skip this turn']) {
    expect([...container.querySelectorAll('button')].some((b) => b.textContent?.trim().startsWith(label))).toBe(false);
  }
  expect(container.querySelector('.primary')).toBeNull();
});

it('the phone row shows the city-fire line instead of orders', async () => {
  const { view, unit } = await game();
  fire.unit = unit.id;
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(LINE);
  expect(container.querySelectorAll('button').length).toBe(0);
});
