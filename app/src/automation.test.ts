import { expect, it } from 'vitest';
import { isExploring, addAutomatedOrders } from './automation';
import type { Order } from './types';
import { loadWasmModule } from './wasmClient';
import { FixtureClient } from './test/fixtureEngine';
import { coreFixture } from './test/coreFixture';
import { wallsFixture } from './test/wallsFixture';

it('keeps free veteran orders (PromoteUnit, RenameUnit) when auto-explore builds its move (#1535)', async () => {
  await loadWasmModule();
  const setup = wallsFixture();
  const client = new FixtureClient();
  client.load(coreFixture(setup.fixture));
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === 0)!;
  const queued: Order[] = [
    { type: 'SetAutomation', unit: unit.id, automation: 'Explore' },
    { type: 'PromoteUnit', unit: unit.id, perk: 'Shock' },
    { type: 'RenameUnit', unit: unit.id, name: 'First Phalanx' },
  ];
  const submitted = await addAutomatedOrders(view, queued);
  expect(submitted).toContainEqual({ type: 'PromoteUnit', unit: unit.id, perk: 'Shock' });
  expect(submitted).toContainEqual({ type: 'RenameUnit', unit: unit.id, name: 'First Phalanx' });
  expect(submitted.some((o) => (o.type === 'MoveUnitPath' || o.type === 'MoveUnit' || o.type === 'SetAutomation') && 'unit' in o && o.unit === unit.id)).toBe(true);
});

it('a manual order overrides exploration before the turn ends', () => {
  const client = new FixtureClient();
  client.load(coreFixture(wallsFixture().fixture));
  const unit = { ...client.view(0).units[0], automation: 'Explore' as const };
  expect(isExploring(unit, [])).toBe(true);
  expect(isExploring(unit, [{ type: 'SkipUnit', unit: unit.id }])).toBe(false);
  expect(isExploring({ ...unit, automation: null }, [{ type: 'SetAutomation', unit: unit.id, automation: 'Explore' }])).toBe(true);
});
