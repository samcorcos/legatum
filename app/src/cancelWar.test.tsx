// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { cancelWar } from './cancelWar';
import { fromOffset } from './hex';
import { undoNotice } from './notice';
import { useGame } from './store';
import { coreFixture } from './test/coreFixture';
import { FakeSocket } from './test/fakeSocket';
import { FixtureClient, idxOf, refreshVision, spawnUnit, stateFromCore } from './test/fixtureEngine';
import { warPromptCoreSave } from './test/warPromptFixture';
import type { ServerMsg } from './remote';
import type { Hex, Order } from './types';
import { GameErrorToast } from './screens/GameScreen';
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

/** Two Wars, each with a route across that empire's land, and a move that needs neither. */
function two() {
  const s = stateFromCore(warPromptCoreSave(false, false, 4)), at = (team: number, q: number, r: number): Hex => ({ q: s.cities[team]!.pos.q + q, r: s.cities[team]!.pos.r + r });
  const route = (team: number): Order => ({ type: 'MoveUnitPath', unit: spawnUnit(s, 0, 'Spearman', at(team, -2, 1), false).id, to: at(team, -1, -1), path: [at(team, -1, 0), at(team, -1, -1)] });
  const routes = [route(1), route(2)], plain: Order = { type: 'MoveUnit', unit: spawnUnit(s, 0, 'Spearman', fromOffset(12, 3), false).id, to: fromOffset(13, 3) };
  for (const p of s.players) p.explored.fill(1);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(coreFixture(s));
  const wars: Order[] = [1, 2].map((against) => ({ type: 'DeclareWar', against, breach: false }));
  expect(client.validate(0, [...wars, ...routes, plain])).toEqual([]);
  expect(client.validate(0, [...routes, plain]).map((e) => e.index)).toEqual([0, 1]);
  return { client, wars, routes, plain };
}

describe('online', () => {
  class Socket extends FakeSocket {
    static last: Socket;
    constructor(url: string) { super(url); Socket.last = this; }
  }
  beforeEach(() => vi.stubGlobal('WebSocket', Socket));
  afterEach(() => { useGame.getState().leaveOnline(); vi.unstubAllGlobals(); });

  /** The same plan in an online game. `answer` is the host's engine replying to the oldest list it has not answered.
   * An `old` host is on a version from before answers named their list. */
  function join(list: Order[], client: FixtureClient, old = false) {
    const view = client.view(0);
    useGame.setState({ screen: 'join', client: null, views: null, orders: [[]], errors: [[]], net: { status: { mode: 'server', has_game: true, turn: 1, seats: [], is_local: true }, mySeat: null, seats: [], conn: 'closed' } } as never);
    useGame.getState().joinSeat(0, 'Ada');
    let held: Order[] = [], inbox: { orders: Order[]; revision?: number }[] = [], read = 0, past = 0, last: ServerMsg;
    /** The host takes in every list on the wire as it arrives, and answers in its own time. */
    const receive = () => {
      const lists = Socket.last.sent.filter((m) => m.type === 'orders') as { orders: Order[]; revision?: number }[];
      for (; read < lists.length; read++) { held = lists[read]!.orders; inbox.push(lists[read]!); }
      return inbox;
    };
    const readies = () => Socket.last.sent.filter((m) => m.type === 'ready').length;
    const welcome = () => {
      Socket.last.open();
      Socket.last.push({ type: 'seat_token', seat: 0, token: 'seat', game_id: 'g1' } as never);
      Socket.last.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: held } as never);
      Socket.last.push({ type: 'view', view: { ...view } });
    };
    const answer = (at = 0) => {
      const { orders, revision } = receive().splice(at, 1)[0]!;
      last = { type: 'validation', errors: client.validate(0, orders), ...(old ? {} : { revision }) };
      Socket.last.push(last);
    };
    const host = {
      view, orders: list, answer,
      answerAll: () => { while (receive().length) answer(); },
      waiting: () => receive().length,
      /** The oldest answer never arrives, though the connection stays open. */
      lose: () => { receive().shift(); },
      /** The last answer arrives once more. */
      repeat: () => Socket.last.push(last),
      readied: () => past + readies(),
      refresh: (turn = view.turn) => Socket.last.push({ type: 'view', view: { ...view, turn } }),
      drop: () => { receive(); inbox = []; read = 0; past += readies(); Socket.last.drop(); },
      /** The newest list is lost on its way: the host still holds the one before. */
      forget: () => { const was = held; receive().pop(); held = was; },
      back: () => { vi.advanceTimersByTime(8000); inbox = []; read = 0; welcome(); },
    };
    welcome();
    edit(() => list);
    return host;
  }
  const online = (plan: (unit: number, other: number) => Order[], bad: Order[] = [], old = false) => { const { orders, client } = play(plan); return join([...bad, ...orders], client, old); };
  const edit = (fn: (orders: Order[]) => Order[]) => useGame.getState().editOrders(fn);
  const crossing = (unit: number): Order => ({ type: 'MoveUnitPath', unit, to: beyond, path: [theirs, beyond] });
  const goHome = (unit: number): Order => ({ type: 'MoveUnit', unit, to: home });
  const dropped = 'War on Switzerland cancelled, with 1 order that needed it';
  const changed = 'The turn or orders changed. Review them before ending the turn.';
  const now = () => useGame.getState();

  it('takes back what the host then refuses, under the same Undo, when a new view of the turn comes first', () => {
    const { orders, answer, refresh, waiting } = online((unit, other) => [goHome(other), war, crossing(unit)]);
    answer();
    cancelWar(1);
    expect(left()).toEqual([orders[0], orders[2]]);
    refresh();
    expect(left()).toEqual([orders[0], orders[2]]);
    answer();
    expect(left()).toEqual([orders[0]]);
    expect(said()).toBe(dropped);
    answer();
    expect(waiting()).toBe(0);
    undoNotice();
    expect(left()).toEqual(orders);
  });

  it.each([['answered', true], ['not answered', false]])('leaves an order the host refused anyway, when the host had %s before the cancel', (_, first) => {
    const wrong: Order = { type: 'MoveUnit', unit: 9999, to: home };
    const { orders, answer, answerAll } = online((unit, other) => [goHome(other), war, crossing(unit)], [wrong]);
    if (first) answer();
    cancelWar(1);
    answerAll();
    expect(left()).toEqual([wrong, orders[1]]);
    expect(said()).toBe(dropped);
    expect(now().errors[0]).toMatchObject([{ index: 0 }]);
  });

  it('two quick cancels take back what each War carried', () => {
    const { client, wars, routes, plain } = two();
    const host = join([...wars, ...routes, plain], client);
    cancelWar(1);
    cancelWar(2);
    expect(left()).toEqual([...routes, plain]);
    host.answerAll();
    expect(left()).toEqual([plain]);
    expect(said()).toMatch(/cancelled, with 1 order that needed it$/);
    undoNotice();
    expect(left()).toEqual([wars[1], routes[1], plain]);
  });

  it('an unrelated edit before the answer changes nothing else, and Undo keeps it', () => {
    const { orders, answer, answerAll } = online((unit, other) => [goHome(other), war, crossing(unit)]);
    answer();
    cancelWar(1);
    edit((all) => all.slice(1));
    answerAll();
    expect(left()).toEqual([]);
    expect(said()).toBe(dropped);
    undoNotice();
    expect(left()).toEqual(orders.slice(1));
  });

  it('an edit that gets in the way of an order is the player’s to fix', () => {
    const { orders, answerAll } = online((unit, other) => [goHome(other), war, crossing(unit)]);
    answerAll();
    cancelWar(1);
    const wrong: Order = { type: 'MoveUnit', unit: 9999, to: home };
    edit((all) => [...all, wrong]);
    answerAll();
    expect(left()).toEqual([orders[0], wrong]);
  });

  it.each([['declaring again', () => edit((all) => [...all, war])], ['Undo', undoNotice]])('%s before the answer keeps the orders that need the War', (_, again) => {
    const { orders, answerAll } = online((unit, other) => [goHome(other), war, crossing(unit)]);
    cancelWar(1);
    again();
    answerAll();
    expect(left()).toHaveLength(3);
    expect(left()).toEqual(expect.arrayContaining(orders));
    expect(now().errors[0]).toEqual([]);
  });

  const wrong: Order = { type: 'MoveUnit', unit: 9999, to: home };
  it('a cancelled War is not blamed for an order refused after a lost answer', () => {
    const { orders, answer, lose } = online((unit) => [war, goHome(unit)]);
    answer();
    cancelWar(1);
    lose();
    // The player's next edit gets in the way of an order that never needed the War.
    edit((all) => [{ type: 'SleepUnit', unit: (orders[1] as { unit: number }).unit }, ...all]);
    const list = left();
    answer();
    expect(now().errors[0]).toMatchObject([{ index: 1 }]);
    expect(list).toHaveLength(2);
    expect(left()).toEqual(list);
  });

  it('a repeated answer is ignored', () => {
    const { orders, answer, repeat } = online((unit, other) => [goHome(other), war, crossing(unit)]);
    answer();
    cancelWar(1);
    edit((all) => [...all, wrong]);
    repeat();
    repeat();
    expect(now().warCancelled).not.toBeNull();
    answer();
    answer();
    expect(left()).toEqual([orders[0], wrong]);
  });

  it('an answer that comes after the answer to a newer list is ignored', () => {
    const { orders, answer, waiting } = online((unit, other) => [goHome(other), war, crossing(unit)]);
    edit((all) => [...all, wrong]);
    answer(1);
    expect(now().errors[0]).toMatchObject([{ index: 3 }]);
    answer();
    expect(waiting()).toBe(0);
    expect(now().errors[0]).toMatchObject([{ index: 3 }]);
    expect(left()).toEqual([...orders, wrong]);
  });

  describe('Ready', () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => { vi.useRealTimers(); });

    it.each([['', false], [', through a refreshed view', true]])('asks for another look when an order went%s', async (_, view) => {
      const { answer, readied, refresh } = online((unit, other) => [goHome(other), war, crossing(unit)]);
      answer();
      cancelWar(1);
      const ready = now().toggleReady();
      if (view) refresh();
      expect(now().busy).toBe('Checking your orders…');
      answer();
      answer();
      await ready;
      expect(readied()).toBe(0);
      expect(now()).toMatchObject({ busy: null, ready: [false], error: changed });
      await now().toggleReady();
      expect(readied()).toBe(1);
    });

    it.each([['', false], [', through a refreshed view', true]])('goes through once the host has nothing to take back%s', async (_, view) => {
      const { answer, readied, refresh } = online((_unit, other) => [goHome(other), war]);
      answer();
      cancelWar(1);
      const ready = now().toggleReady();
      if (view) refresh();
      expect(readied()).toBe(0);
      answer();
      await ready;
      expect(readied()).toBe(1);
      expect(now()).toMatchObject({ busy: null, ready: [true], error: null });
    });

    const silent = 'The host isn’t answering.', notYet = 'The host hasn’t checked your orders yet. Press Ready again.';
    /** Ready, and the host says nothing for as long as the game waits. */
    const wait = async () => { const ready = now().toggleReady(); await vi.advanceTimersByTimeAsync(5000); await ready; };

    it.each([['', false], [' by a host on an older version', true]])('offers to reconnect the second time an answer is lost%s, and then Ready goes through', async (_, old) => {
      const { orders, answer, answerAll, back, lose, readied } = online((_unit, other) => [goHome(other), war], [], old);
      answer();
      cancelWar(1);
      lose();
      render(<GameErrorToast />);
      await wait();
      expect(now().error).toBe(notYet);
      expect(screen.queryByRole('button', { name: 'Reconnect' })).toBeNull();
      await wait();
      expect(now()).toMatchObject({ error: silent, ready: [false] });
      const before = Socket.last;
      fireEvent.click(screen.getByRole('button', { name: 'Reconnect' }));
      expect(Socket.last).not.toBe(before);
      expect(now().error).toBeNull();
      back();
      expect(left()).toEqual([orders[0]]);
      const ready = now().toggleReady();
      answerAll();
      await ready;
      expect(readied()).toBe(1);
      expect(now()).toMatchObject({ ready: [true], error: null });
    });

    it('reconnecting keeps a cancel that never reached the host', async () => {
      const { orders, answer, back, forget } = online((_unit, other) => [goHome(other), war]);
      answer();
      cancelWar(1);
      forget();
      await wait();
      await wait();
      now().rejoinOnline();
      back();
      expect(left()).toEqual([orders[0]]);
    });

    it('a late answer takes the offer to reconnect away', async () => {
      const { answer, readied } = online((_unit, other) => [goHome(other), war]);
      answer();
      cancelWar(1);
      await wait();
      await wait();
      expect(now().error).toBe(silent);
      answer();
      expect(now().error).toBeNull();
      await now().toggleReady();
      expect(readied()).toBe(1);
    });

    it('the answer to an earlier list with the same orders does not let Ready through', async () => {
      const { answer, lose, readied, view } = online((_unit, other) => [goHome(other)]);
      const plain = left();
      edit((all) => [...all, war]);
      cancelWar(1);
      expect(left()).toEqual(plain);
      const ready = now().toggleReady();
      answer();
      await vi.advanceTimersByTimeAsync(0);
      expect(now()).toMatchObject({ busy: 'Checking your orders…', warCancelled: view.turn });
      // The host holds the War until the cancel reaches it.
      answer();
      lose();
      await vi.advanceTimersByTimeAsync(5000);
      await ready;
      expect(readied()).toBe(0);
    });

    it('a repeated answer does not let Ready through', async () => {
      const { answer, readied, repeat } = online((_unit, other) => [goHome(other), war]);
      answer();
      cancelWar(1);
      const ready = now().toggleReady();
      repeat();
      await vi.advanceTimersByTimeAsync(0);
      expect(now().busy).toBe('Checking your orders…');
      expect(readied()).toBe(0);
      answer();
      await ready;
      expect(readied()).toBe(1);
    });

    it('stops waiting for a host that does not answer, and a late answer never submits', async () => {
      const { orders, answerAll, readied } = online((unit, other) => [goHome(other), war, crossing(unit)]);
      cancelWar(1);
      for (let press = 0; press < 2; press++) {
        const ready = now().toggleReady();
        expect(now().busy).toBe('Checking your orders…');
        await vi.advanceTimersByTimeAsync(5000);
        await ready;
        expect(now()).toMatchObject({ busy: null, ready: [false], error: press ? silent : notYet });
      }
      answerAll();
      await vi.advanceTimersByTimeAsync(5000);
      expect(readied()).toBe(0);
      expect(left()).toEqual([orders[0]]);
      await now().toggleReady();
      expect(readied()).toBe(1);
    });

    it('a new turn ends the wait and submits nothing', async () => {
      const { answer, readied, refresh, view } = online((unit, other) => [goHome(other), war, crossing(unit)]);
      answer();
      cancelWar(1);
      const ready = now().toggleReady();
      refresh(view.turn + 1);
      await ready;
      expect(readied()).toBe(0);
      expect(now()).toMatchObject({ busy: null, orders: [[]], ready: [false] });
      await now().toggleReady();
      expect(readied()).toBe(1);
    });

    it('a lost connection ends the wait, and after it Ready asks the host again', async () => {
      const { orders, answer, answerAll, back, drop, readied, waiting } = online((unit, other) => [goHome(other), war, crossing(unit)]);
      answer();
      cancelWar(1);
      const first = now().toggleReady();
      drop();
      await first;
      expect(readied()).toBe(0);
      expect(now().busy).toBeNull();
      back();
      expect(left()).toEqual([orders[0], orders[2]]);
      const second = now().toggleReady();
      expect(waiting()).toBe(1);
      answerAll();
      await second;
      expect(readied()).toBe(0);
      expect(left()).toEqual([orders[0]]);
      expect(now().error).toBe(changed);
    });

    it('cancelling a War the host never answered for, after a reconnect, still takes back its orders', () => {
      const { orders, answerAll, back, drop } = online((unit, other) => [goHome(other), war, crossing(unit)]);
      drop();
      back();
      expect(left()).toEqual(orders);
      cancelWar(1);
      answerAll();
      expect(left()).toEqual([orders[0]]);
    });

    /** Cancels, declarations, edits, Undo, slow answers, refreshed views, reconnects and Ready, in any order. */
    it.each(Array.from({ length: 100 }, (_, i) => i + 1))('random sequence %i leaves no order that needed a cancelled War, and loses no other', async (seed) => {
      let n = seed * 7919;
      const roll = (k: number) => { n = (Math.imul(n, 1103515245) + 12345) >>> 0; return (n >>> 16) % k; };
      const { client, wars, routes, plain } = two();
      const same = (a: Order) => (b: Order) => JSON.stringify(a) === JSON.stringify(b), has = (o: Order) => left().some(same(o));
      const nonsense: Order = { type: 'MoveUnit', unit: 9999, to: home }, others = [plain, nonsense];
      const host = join([...wars, ...routes, plain], client, seed % 2 === 0); // Every other host is on an older version.
      const toggle = (o: Order) => edit((all) => (has(o) ? all.filter((x) => !same(o)(x)) : [...all, o]));
      const trail: string[] = [], shown = new Set<string>();
      const look = () => { for (const e of now().errors[0]!) shown.add(JSON.stringify(left()[e.index])); };
      let away = false, lost = false;
      for (let step = 0; step < 16; step++) {
        const kind = roll(10), i = roll(2), kept = others.map(has), undo = now().notice;
        if (kind < 3) { if (has(wars[i]!)) cancelWar(i + 1); else toggle(wars[i]!); }
        else if (kind === 3) undoNotice();
        else if (kind === 4) toggle(others[i]!);
        else if (kind === 5) { if (has(wars[i]!) && !has(routes[i]!)) toggle(routes[i]!); }
        else if (kind === 6) { if (!away && host.waiting()) host.answer(); }
        else if (kind === 7) { if (!away) host.refresh(); }
        else if (kind === 8) { if (away) host.back(); else { lost ||= host.waiting() > 0; host.drop(); } away = !away; }
        else void now().toggleReady();
        trail.push(`${kind}${i}`);
        await vi.advanceTimersByTimeAsync(0);
        look();
        // Only the player's own edit changes an order no War carried. Undo never undoes a later one.
        if (kind !== 4 && kind !== 8) expect(others.map(has), `${seed}: ${trail.join(' ')} ${undo?.text}`).toEqual(kept);
      }
      if (away) host.back();
      await vi.advanceTimersByTimeAsync(5000); // A Ready still waiting gives up.
      const ready = now().toggleReady();
      host.answerAll();
      await vi.advanceTimersByTimeAsync(5000);
      await ready;
      look();
      expect(host.waiting()).toBe(0);
      expect(now()).toMatchObject({ busy: null });
      const why = `${seed}: ${trail.join(' ')}`, list = left(), refused = client.validate(0, list).map((e) => list[e.index]!).filter((o) => routes.some(same(o)));
      // Only an answer lost with its connection can hide why an order is refused. Then the player is shown that it is.
      if (!lost) expect(refused, why).toEqual([]);
      for (const o of refused) expect([...shown], why).toContain(JSON.stringify(o));
      for (const i of [0, 1]) if (has(wars[i]!) && has(routes[i]!)) expect(refused, why).not.toContainEqual(routes[i]);
    });
  });
});
