// #2099 and PR 2127: on the turn War is declared, a unit that fights only at range shoots a target of that War from a tap
// (it never charges it), and its card offers the shot. Shot versus melee is decided on the war view
// (`withQueuedWars(view, queuedWarTeams(view, orders))`), as the target tags and the forecast are.
// @vitest-environment happy-dom
import { renderHook } from '@testing-library/react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { moveSelected } from './commands';
import { useGame } from './store';
import { loadWasmModule } from './wasmClient';
import { FixtureClient } from './test/fixtureEngine';
import { warPromptCoreSave } from './test/warPromptFixture';
import { useUnitCard } from './ui/unitCardModel';
import type { Order } from './types';

const harmonia = { q: 19, r: 8 }; // fromOffset(23, 8)
const declare: Order = { type: 'DeclareWar', against: 1, breach: false };

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => useGame.setState(useGame.getInitialState(), true));

function game(orders: Order[]) {
  const client = new FixtureClient();
  client.load(warPromptCoreSave(false, true));
  const view = client.view(0);
  // The fixture's empires have met, so the prompts built on it name the Swiss (the e2e specs expect that).
  expect(view.diplomacy.met).toContain(1);
  const archer = view.units.find((u) => u.owner === view.me && u.kind === 'Archer')!;
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view, client.view(1)], orders: [orders, []], seat: 0, selection: { kind: 'unit', id: archer.id } });
  return { view, archer };
}

it('a tap on the enemy city shoots it once War is declared this turn, and the card offers the shot', () => {
  const { view, archer } = game([declare]);
  expect(renderHook(() => useUnitCard(archer, view)).result.current.canShoot).toBe(true);
  moveSelected(harmonia);
  const orders = useGame.getState().orders[0];
  expect(orders).toContainEqual({ type: 'RangedAttack', unit: archer.id, target: harmonia });
  expect(orders.some((o) => (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === archer.id)).toBe(false);
});

it('at Peace with no War declared, the card offers no shot and the tap never queues one', () => {
  const { view, archer } = game([]);
  expect(renderHook(() => useUnitCard(archer, view)).result.current.canShoot).toBe(false);
  moveSelected(harmonia);
  expect(useGame.getState().orders[0].some((o) => o.type === 'RangedAttack')).toBe(false);
});
