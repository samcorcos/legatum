// @vitest-environment happy-dom
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { cancelWar } from './cancelWar';
import { fromOffset } from './hex';
import { undoNotice } from './notice';
import { useGame } from './store';
import { coreFixture } from './test/coreFixture';
import { FakeSocket } from './test/fakeSocket';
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

it('keeps an attack on a shared defender while another declaration still brings them in', () => {
  const defended = (against: number): Order => ({ type: 'DeclareWar', against, breach: false });
  const { view, client, scout, orders } = shared(defended(1), defended(2));
  expect(client.validate(0, orders)).toEqual([]);
  cancelWar(1);
  expect(left()).toEqual([orders[1], orders[2]]);
  expect(client.validate(0, left())).toEqual([]);
  expect(said()).toBe('War on Switzerland cancelled');
  cancelWar(2);
  expect(left()).toEqual([]);
  expect(said()).toMatch(/cancelled, with 1 order that needed it$/);
  expect(view.units.some((u) => u.id === scout)).toBe(true);
});

/** Empire 3 is allied to both 1 and 2; your Spearman attacks its Scout. */
function shared(...wars: Order[]) {
  const s = stateFromCore(warPromptCoreSave(false, false, 4));
  const spear = s.units.find((u) => u.owner === 0)!, scout = s.units.find((u) => u.kind === 'Scout')!;
  scout.owner = 3;
  for (const r of s.diplomacy!.relations) if (r.b === 3 && r.a > 0) { r.state = 'Alliance'; r.security = { id: r.a, started_turn: 0, protected_until: 0 }; }
  refreshVision(s);
  const client = new FixtureClient();
  client.load(coreFixture(s));
  const view = client.view(0), orders: Order[] = [...wars, { type: 'MoveUnit', unit: spear.id, to: scout.pos }];
  useGame.setState({ client, humans: [0], seat: 0, views: [view], orders: [orders], errors: [[]], ready: [false] });
  return { view, client, scout: scout.id, orders };
}

describe('online', () => {
  class Socket extends FakeSocket {
    static last: Socket;
    constructor(url: string) { super(url); Socket.last = this; }
  }
  beforeEach(() => vi.stubGlobal('WebSocket', Socket));
  afterEach(() => { useGame.getState().leaveOnline(); vi.unstubAllGlobals(); });

  /** The same plan in an online game. `answer` is the host's engine replying to the oldest list it has not answered. */
  function join(plan: (unit: number, other: number) => Order[], bad: Order[] = []) {
    const { orders, client } = play(plan), view = client.view(0), list = [...bad, ...orders];
    useGame.setState({ screen: 'join', client: null, views: null, orders: [[]], errors: [[]], net: { status: { mode: 'server', has_game: true, turn: 1, seats: [], is_local: true }, mySeat: null, seats: [], conn: 'closed' } } as never);
    useGame.getState().joinSeat(0, 'Ada');
    const socket = Socket.last;
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] } as never);
    socket.push({ type: 'view', view });
    let answered = socket.sent.filter((m) => m.type === 'orders').length;
    const waiting = () => socket.sent.filter((m) => m.type === 'orders').slice(answered);
    const answer = () => { const sent = waiting()[0]!; answered++; socket.push({ type: 'validation', errors: client.validate(0, sent.orders as Order[]) }); };
    useGame.getState().editOrders(() => list);
    return { socket, view, orders: list, answer, waiting, readied: () => socket.sent.filter((m) => m.type === 'ready').length };
  }
  const crossing = (unit: number): Order => ({ type: 'MoveUnitPath', unit, to: beyond, path: [theirs, beyond] });
  const goHome = (unit: number): Order => ({ type: 'MoveUnit', unit, to: home });
  const dropped = 'War on Switzerland cancelled, with 1 order that needed it';

  it('takes back what the host then refuses, under the same Undo, when a new view of the turn comes first', () => {
    const { orders, answer, socket, view, waiting } = join((unit, other) => [goHome(other), war, crossing(unit)]);
    answer();
    cancelWar(1);
    expect(left()).toEqual([orders[0], orders[2]]);
    socket.push({ type: 'view', view: { ...view } });
    expect(left()).toEqual([orders[0], orders[2]]);
    answer();
    expect(left()).toEqual([orders[0]]);
    expect(said()).toBe(dropped);
    answer();
    expect(waiting()).toEqual([]);
    expect(useGame.getState().hostCheck).toBeNull();
    undoNotice();
    expect(left()).toEqual(orders);
  });

  it.each([['answered', true], ['not answered', false]])('leaves an order the host refused anyway, when the host had %s before the cancel', (_, first) => {
    const wrong: Order = { type: 'MoveUnit', unit: 9999, to: home };
    const { orders, answer } = join((unit, other) => [goHome(other), war, crossing(unit)], [wrong]);
    if (first) answer();
    cancelWar(1);
    if (!first) answer();
    answer();
    expect(left()).toEqual([wrong, orders[1]]);
    expect(said()).toBe(dropped);
    answer();
    expect(useGame.getState().errors[0]).toMatchObject([{ index: 0 }]);
  });

  it('Ready waits for the host, and asks for another look when an order went', async () => {
    const { answer, readied } = join((unit, other) => [goHome(other), war, crossing(unit)]);
    answer();
    cancelWar(1);
    const ready = useGame.getState().toggleReady();
    expect(readied()).toBe(0);
    expect(useGame.getState().busy).toBe('Checking your orders…');
    answer();
    answer();
    await ready;
    expect(readied()).toBe(0);
    expect(useGame.getState()).toMatchObject({ busy: null, ready: [false], error: 'The turn or orders changed. Review them before ending the turn.' });
    await useGame.getState().toggleReady();
    expect(readied()).toBe(1);
  });

  it('Ready goes through once the host has nothing to take back', async () => {
    const { answer, readied } = join((_, other) => [goHome(other), war]);
    answer();
    cancelWar(1);
    const ready = useGame.getState().toggleReady();
    expect(readied()).toBe(0);
    answer();
    await ready;
    expect(readied()).toBe(1);
    expect(useGame.getState()).toMatchObject({ busy: null, ready: [true], error: null });
  });

  it('a lost connection ends the wait', async () => {
    const { answer, socket, readied } = join((unit, other) => [goHome(other), war, crossing(unit)]);
    answer();
    cancelWar(1);
    const ready = useGame.getState().toggleReady();
    socket.drop();
    await ready;
    expect(readied()).toBe(0);
    expect(useGame.getState()).toMatchObject({ busy: null, hostCheck: null });
  });
});
