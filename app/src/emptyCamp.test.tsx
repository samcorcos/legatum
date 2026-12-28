// An Archer sent to an empty Barbarian camp walks in and earns its Gold; only Ranged Attack shoots it (maintainer,
// 2026-12-27). Orders go through the map's own command and resolve in the real core.
// @vitest-environment happy-dom
import { renderHook } from '@testing-library/react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { moveSelected } from './commands';
import { distance, fromOffset } from './hex';
import { landTargets } from './map/targetTags';
import { useGame } from './store';
import { bombardFixture } from './test/bombardFixture';
import { coreFixture } from './test/coreFixture';
import { BARBARIAN, FixtureClient, refreshVision, spawnUnit } from './test/fixtureEngine';
import type { Hex } from './types';
import { useUnitCard } from './ui/unitCardModel';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => useGame.setState(useGame.getInitialState(), true));

function game({ guard = false, from }: { guard?: boolean; from?: Hex } = {}) {
  const fx = bombardFixture();
  if (from) fx.fixture.units.find((u) => u.id === fx.campArcher)!.pos = from;
  delete fx.fixture.barbarians!.camps[0].rite; // a wild camp: one your own team raised pays nothing
  if (guard) fx.fixture.barbarians!.camps[0].guard = spawnUnit(fx.fixture, BARBARIAN, 'Spearman', fx.campAt, false).id;
  refreshVision(fx.fixture);
  const client = new FixtureClient();
  client.load(coreFixture(fx.fixture));
  const view = client.view(0);
  const archer = view.units.find((u) => u.id === fx.campArcher)!;
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view, client.view(1), client.view(2)], orders: [[], [], []], seat: 0, selection: { kind: 'unit', id: archer.id } });
  const order = () => useGame.getState().orders[0].find((o) => 'unit' in o && o.unit === archer.id);
  const gold = () => client.view(0).players[0].gold;
  return { client, view, archer, campAt: fx.campAt, order, gold };
}

it('walks in from beside the camp, clears it and earns its Gold', () => {
  const g = game();
  expect(distance(g.archer.pos, g.campAt)).toBeLessThanOrEqual(g.archer.range);
  moveSelected(g.campAt);
  expect(g.order()).toMatchObject({ type: 'MoveUnit', to: g.campAt });
  const { events } = g.client.endTurn({ 0: [g.order()!], 1: [], 2: [] });
  expect(events).toContainEqual(expect.objectContaining({ type: 'BarbarianCampCleared', unit: g.archer.id, gold: 50 }));
  expect(g.client.view(0).units.find((u) => u.id === g.archer.id)!.pos).toEqual(g.campAt);
});

it('a camp more than a turn away is a route to it, never a shot', () => {
  const g = game({ from: fromOffset(2, 8) });
  moveSelected(g.campAt);
  expect(g.order()).toMatchObject({ type: 'MoveUnitPath', to: g.campAt });
});

it('Ranged Attack still shoots the empty camp, and the card offers it without leading with it', () => {
  const g = game();
  const card = renderHook(() => useUnitCard(g.archer, g.view)).result.current;
  expect(card.canShoot).toBe(true);
  expect(card.lead).not.toBe('ranged');
  expect(landTargets(g.view, g.archer)).toEqual([]);
  expect(landTargets(g.view, g.archer, true)).toEqual([{ at: g.campAt, mode: 'Ranged' }]);
  useGame.setState({ mode: 'ranged' });
  moveSelected(g.campAt);
  expect(g.order()).toEqual({ type: 'RangedAttack', unit: g.archer.id, target: g.campAt });
});

it('a camp with a defender is still shot', () => {
  const g = game({ guard: true });
  expect(landTargets(g.view, g.archer)).toEqual([{ at: g.campAt, mode: 'Ranged' }]);
  moveSelected(g.campAt);
  expect(g.order()).toEqual({ type: 'RangedAttack', unit: g.archer.id, target: g.campAt });
});
