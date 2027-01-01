// @vitest-environment happy-dom
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { cancelWar } from './cancelWar';
import { fromOffset } from './hex';
import { undoNotice } from './notice';
import { useGame } from './store';
import { coreFixture } from './test/coreFixture';
import { FixtureClient, idxOf, refreshVision, spawnUnit, stateFromCore } from './test/fixtureEngine';
import { warPromptCoreSave } from './test/warPromptFixture';
import type { Hex, Order } from './types';
import { SeatBar } from './ui/SeatBar';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); useGame.setState(useGame.getInitialState(), true); });

const city = fromOffset(23, 8), by = (q: number, r: number): Hex => ({ q: city.q + q, r: city.r + r });
// Swiss land is the city and the six tiles around it. `theirs` is its west tile, with neutral ground on both sides.
const west = by(-2, 1), theirs = by(-1, 0), beyond = by(-1, -1), home = by(-3, 1), war: Order = { type: 'DeclareWar', against: 1, breach: false };

function play(plan: (unit: number, other: number) => Order[], { sea = false, ally = false, scout = fromOffset(5, 6) } = {}) {
  const s = stateFromCore(warPromptCoreSave());
  const spear = s.units.find((u) => u.owner === 0)!;
  spear.pos = west;
  s.units.find((u) => u.kind === 'Scout')!.pos = scout;
  const other = spawnUnit(s, 0, 'Spearman', by(-4, 1), false);
  if (sea) for (let i = 0; i < s.terrain.length; i++) if (![west, theirs, beyond].some((h) => idxOf(s, h) === i) && s.owner[i] === -1) s.terrain[i] = 'Ocean';
  if (ally) for (const r of s.diplomacy!.relations) { r.state = 'Alliance'; r.security = { id: 1, started_turn: 0, protected_until: 0 }; }
  for (const p of s.players) p.explored.fill(1);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(coreFixture(s));
  const view = client.view(0), orders = plan(spear.id, other.id);
  const check = (list: Order[]) => client.validate(0, list);
  // Declared, every order here is one the engine takes.
  expect(check(orders)).toEqual([]);
  useGame.setState({ client, humans: [0], seat: 0, views: [view], orders: [orders], errors: [[]], ready: [false] });
  return { orders, check, client };
}
const left = () => useGame.getState().orders[0]!;
const said = () => useGame.getState().notice?.text;

it.each([
  ['a route across their land to neutral ground', false, (unit: number): Order => ({ type: 'MoveUnitPath', unit, to: beyond, path: [theirs, beyond] })],
  ['a move whose only way crosses their land', true, (unit: number): Order => ({ type: 'MoveUnit', unit, to: beyond })],
])('cancelling a War takes back %s, and Undo restores it', (_, sea, order) => {
  const { orders, check } = play((unit, other) => [...(sea ? [] : [{ type: 'MoveUnit', unit: other, to: home } as Order]), war, order(unit)], { sea });
  cancelWar(1);
  expect(left()).toEqual(orders.slice(0, orders.indexOf(war)));
  expect(check(left())).toEqual([]);
  expect(said()).toBe('War on Switzerland cancelled, with 1 order that needed it');
  undoNotice();
  expect(left()).toEqual(orders);
});

it('keeps a move that has another way round', () => {
  const { orders } = play((unit) => [war, { type: 'MoveUnit', unit, to: beyond }]);
  cancelWar(1);
  expect(left()).toEqual([orders[1]]);
  expect(said()).toBe('War on Switzerland cancelled');
});

it('cancelling a War on an ally, which starts next turn, takes back its attack and keeps other moves', () => {
  const scout = by(-3, 0), breach: Order = { type: 'DeclareWar', against: 1, breach: true };
  const { orders } = play((unit, other) => [breach, { type: 'MoveUnit', unit, to: scout }, { type: 'MoveUnit', unit: other, to: home }], { ally: true, scout });
  cancelWar(1);
  expect(left()).toEqual([orders[2]]);
  undoNotice();
  expect(left()).toEqual(orders);
});

it('the × in the list of orders cancels the War the same way', () => {
  const { orders } = play((unit, other) => [{ type: 'MoveUnit', unit: other, to: home }, war, { type: 'MoveUnitPath', unit, to: beyond, path: [theirs, beyond] }]);
  const bar = render(<SeatBar />);
  fireEvent.click(bar.container.querySelector('.orders-toggle')!);
  fireEvent.click(bar.container.querySelector('#pending-orders [aria-label*="War"]')!);
  expect(left()).toEqual([orders[0]]);
  undoNotice();
  expect(left()).toEqual(orders);
});

it('online, takes back what the host then refuses, under the same Undo', () => {
  const { orders, client } = play((unit, other) => [{ type: 'MoveUnit', unit: other, to: home }, war, { type: 'MoveUnitPath', unit, to: beyond, path: [theirs, beyond] }]);
  Object.assign(client, { kind: 'remote', validate: () => [] }); // A guest's tab has no engine: the host answers later.
  cancelWar(1);
  expect(left()).toEqual([orders[0], orders[2]]);
  useGame.setState({ errors: [[{ index: 1, message: 'route crosses closed borders' }]] });
  expect(left()).toEqual([orders[0]]);
  expect(said()).toBe('War on Switzerland cancelled, with 1 order that needed it');
  undoNotice();
  expect(left()).toEqual(orders);
});
