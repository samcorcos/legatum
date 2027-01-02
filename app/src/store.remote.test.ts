import { onlineUnitIntros } from './celebrate/unitIntroModel';
import { onlineImposable } from './imposeMemory';
import { MSG_TOO_MANY_WINDOWS } from './remote';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from './store';
import { FixtureClient } from './test/fixtureEngine';
import { FakeSocket } from './test/fakeSocket';
import type { PlayerView } from './types';
import { clearUnitOrder, setUnitOrder } from './orders';
import { answerDecision, undoNotice } from './notice';

class Socket extends FakeSocket {
  static instances: Socket[] = [];
  constructor(url: string) {
    super(url);
    Socket.instances.push(this);
  }
}

let view: PlayerView;
beforeEach(async () => {
  vi.useFakeTimers();
    const storage = new Map([['legatum.lan.seat', JSON.stringify({ seat: 0, name: 'Ana', gameId: 'g1', token: 'seat-token', room: '' })]]);
    vi.stubGlobal('sessionStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => storage.set(key, value),
      removeItem: (key: string) => storage.delete(key),
    });
  Socket.instances = [];
  vi.stubGlobal('WebSocket', Socket);
  const mock = new FixtureClient();
  await mock.newGame(await mock.standardSetup('7', 'India', 'Byzantium', 'Ana', 'Ben'));
  view = mock.view(0);
  useGame.setState({
    screen: 'join', client: null, views: null, orders: [[], []], ready: [false, false],
    net: {
      status: { mode: 'server', has_game: true, turn: 1, seats: [], is_local: true },
      mySeat: null, seats: [], conn: 'closed',
    },
  });
});
afterEach(() => {
  useGame.getState().leaveOnline();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('restores a Fighter Heal, syncs it through edits and carries it into the next timed turn before Ready', () => {
  view.aircraft = [{ id: 901, owner: view.me, kind: 'Fighter', city: 1, hp: 40 }];
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  const heal = { type: 'AirHeal', plane: 901 } as const;
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [heal] });
  socket.push({ type: 'view', view });
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().airHeld[view.me].healing).toEqual([901]);
  const sleep = { type: 'SleepUnit', unit: view.units[0].id } as const;
  useGame.getState().editOrders(() => [sleep]);
  expect(socket.sent.at(-1)).toMatchObject({ type: 'orders', orders: [sleep, heal] });
  useGame.getState().toggleReady();
  useGame.getState().sleepAir(901);
  expect(useGame.getState().ready).toEqual([false]);
  expect(socket.sent.at(-1)).toMatchObject({ type: 'orders', orders: [sleep] });
  useGame.getState().healAir(901);
  expect(socket.sent.at(-1)).toMatchObject({ type: 'orders', orders: [sleep, heal] });
  socket.push({ type: 'turn', turn: 2, events: [], hash: '1', finished: false, winner: null });
  socket.push({ type: 'view', view: { ...view, turn: 2, aircraft: [{ ...view.aircraft[0], hp: 60 }] } });
  expect(socket.sent.at(-1)).toMatchObject({ type: 'orders', turn: 2, orders: [heal] });
  useGame.getState().holdAir(901);
  expect(socket.sent.at(-1)).toMatchObject({ type: 'orders', turn: 2, orders: [] });
});

it('uses the host’s changed Fighter Heal on a same-turn reconnect without dropping a local Bomber rest', () => {
  view.aircraft = [
    { id: 900, owner: view.me, kind: 'Bomber', city: 1, hp: 40 },
    { id: 901, owner: view.me, kind: 'Fighter', city: 1, hp: 40 },
  ];
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  useGame.getState().healAir(900);
  useGame.getState().sleepAir(901);
  socket.close();
  vi.advanceTimersByTime(500);
  const next = Socket.instances[1];
  next.open();
  next.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [{ type: 'AirHeal', plane: 901 }] });
  next.push({ type: 'view', view });
  expect(useGame.getState().airHeld[view.me].healing).toEqual([900, 901]);
  expect(useGame.getState().airHeld[view.me].asleep).toEqual([]);
  useGame.getState().sleepAir(901);
  expect(useGame.getState().airHeld[view.me].asleep).toEqual([901]);
  expect(next.sent.at(-1)).toMatchObject({ type: 'orders', orders: [] });
});

it('shows retained DisbandUnit after a reload before Ready, and lets the user cancel it', () => {
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  const orders = [{ type: 'DisbandUnit' as const, unit: view.units.find((u) => u.owner === 0)!.id }];
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders });
  useGame.getState().toggleReady();
  expect(socket.sent).toEqual([{ type: 'join', seat: 0, name: 'Ana', token: 'seat-token' }]);
  socket.push({ type: 'view', view });
  expect(useGame.getState().orders[0]).toEqual(orders);
  expect(useGame.getState().net?.conn).toBe('open');
  useGame.getState().editOrders(() => []);
  useGame.getState().toggleReady();
  expect(socket.sent.slice(1)).toEqual([
    { type: 'orders', game_id: 'g1', turn: 1, revision: expect.any(Number), orders: [] },
    { type: 'ready', game_id: 'g1', turn: 1, ready: true, active_seconds: 0, workload: expect.objectContaining({ partial: true }) },
  ]);
});

it('replaces the UI orders on reconnect, including a same-turn seat takeover', () => {
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  useGame.getState().editOrders(() => [{ type: 'SleepUnit', unit: view.units[0].id }]);
  socket.close();
  useGame.getState().toggleReady();
  expect(useGame.getState().ready[0]).toBe(false);
  vi.advanceTimersByTime(500);
  const next = Socket.instances[1];
  next.open();
  const orders = [{ type: 'DisbandUnit' as const, unit: view.units[0].id }];
  next.push({ type: 'welcome', seat: 0, game_id: 'g1', orders });
  useGame.getState().toggleReady();
  expect(next.sent).toEqual([{ type: 'join', seat: 0, name: 'Ana', token: 'seat-token' }]);
  next.push({ type: 'view', view });
  expect(useGame.getState().orders[0]).toEqual(orders);
  useGame.getState().toggleReady();
  expect(next.sent.slice(1)).toEqual([
    { type: 'ready', game_id: 'g1', turn: 1, ready: true, active_seconds: 0, workload: expect.objectContaining({ partial: true }) },
  ]);
});

it('keeps an online seat Ready after clearing an idle unit or repeating an unchanged order', () => {
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  const unit = view.units.find((u) => u.owner === 0)!.id;
  useGame.getState().toggleReady();
  const sent = [...socket.sent];
  useGame.getState().editOrders((orders) => clearUnitOrder(orders, unit));
  expect(useGame.getState().ready).toEqual([true]);
  expect(socket.sent).toEqual(sent);

  // A real edit still un-readies and sends orders; repeating it does neither.
  const hold = { type: 'SleepUnit', unit } as const;
  useGame.getState().editOrders((orders) => setUnitOrder(orders, hold));
  expect(useGame.getState().ready).toEqual([false]);
  expect(socket.sent.at(-1)).toMatchObject({ type: 'orders', orders: [hold] });
  useGame.getState().toggleReady();
  const readySent = [...socket.sent];
  useGame.getState().editOrders((orders) => setUnitOrder(orders, { ...hold }));
  expect(useGame.getState().ready).toEqual([true]);
  expect(socket.sent).toEqual(readySent);
  useGame.getState().toggleReady();
  expect(socket.sent.at(-1)).toMatchObject({ type: 'ready', ready: false });
});

it('rejoins with saved first-unit history but does not carry it into a new protocol game', () => {
  const storage = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (key: string) => storage.get(key) ?? null, setItem: (key: string, value: string) => storage.set(key, value) });
  onlineUnitIntros('g1', 0, ['0:musketman']);
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0]; socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  expect(useGame.getState().unitIntros).toEqual(['0:musketman', '0:scout', '0:spearman']);
  socket.push({ type: 'welcome', seat: 0, game_id: 'g2', orders: [] });
  socket.push({ type: 'view', view });
  expect(useGame.getState().unitIntros).toEqual(['0:scout', '0:spearman']);
});

it('an online game reloaded on the turn their last free city fell still offers to impose Peace, and no other turn does (#5029)', () => {
  const storage = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (key: string) => storage.get(key) ?? null, setItem: (key: string, value: string) => storage.set(key, value) });
  const join = (turn: number) => {
    useGame.setState(useGame.getInitialState(), true);
    useGame.getState().joinSeat(0, 'Ana');
    const socket = Socket.instances.at(-1)!; socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
    socket.push({ type: 'view', view: { ...view, turn } });
    return useGame.getState().imposable;
  };
  onlineImposable('g1', view.me, view.turn, [3]);
  expect(join(view.turn)).toEqual([[3]]);
  expect(join(view.turn + 1)).toEqual([[]]);
});

const seatsWithAnaReady = (ready: boolean) => [
  { seat: 0, player: 0, name: 'Ana', faction: 'India', connected: true, ready, orders: 1 },
  { seat: 1, player: 1, name: 'Ben', faction: 'Byzantium', connected: true, ready: false, orders: 2 },
];

/** Joins as Ana with one order the host rejected ("Fix order"), Ready on the host. */
function joinReadyWithRejectedOrder(): Socket {
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  const unit = view.units.find((u) => u.owner === 0)!.id;
  useGame.getState().editOrders(() => [{ type: 'SleepUnit', unit }]);
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'bad order' }] });
  socket.push({ type: 'seats', seats: seatsWithAnaReady(true) } as never);
  expect(useGame.getState().ready).toEqual([true]);
  expect(useGame.getState().errors[0]).toHaveLength(1);
  return socket;
}

it("keeps my order errors and Ready when a teammate's diplomacy sends a same-turn view", () => {
  const socket = joinReadyWithRejectedOrder();
  // A teammate changed a diplomatic order: the host sends a fresh view for this turn, and
  // no seats snapshot follows because the seats did not change.
  socket.push({ type: 'view', view: { ...view } });
  expect(useGame.getState().ready).toEqual([true]);
  expect(useGame.getState().errors).toEqual([[{ index: 0, message: 'bad order' }]]);
});

it('keeps the Undo of a queued War when the host answers with a new view', () => {
  const rival = view.players.find((p) => p.team !== view.team)!;
  const socket = joinReadyWithRejectedOrder();
  expect(answerDecision(() => 'War queued', () => [{ type: 'DeclareWar', against: rival.team }], undefined, undefined, rival.team)).toBe(true);
  const { orders } = useGame.getState();
  socket.push({ type: 'view', view: { ...view } });
  expect(useGame.getState().orders).toBe(orders);
  undoNotice();
  expect(useGame.getState().orders[0]!.some((o) => o.type === 'DeclareWar')).toBe(false);
});

it.each([['host', true], ['guest', false]] as const)('opens the report on the %s when the game is ended, even after an earlier win was put away', (_who, isLocal) => {
  const socket = joinReadyWithRejectedOrder();
  const net = useGame.getState().net!;
  // A game played on past its victory: this seat had closed that outcome, and has a dialog open.
  useGame.setState({ net: { ...net, status: { ...net.status!, is_local: isLocal } }, outcomeDismissed: true, outcomeStage: 'reveal', techOpen: true });
  const ended = { ...view, finished: true, ended_early: true, continued_after_victory: true, winner: view.team };
  socket.push({ type: 'view', view: ended });
  expect(useGame.getState()).toMatchObject({ outcomeDismissed: false, outcomeStage: 'report', techOpen: false, orders: [[]], errors: [[]], ready: [false] });
  // Closed to look at the map, a later view of the same ended game does not bring it back.
  useGame.setState({ outcomeDismissed: true });
  socket.push({ type: 'view', view: { ...ended } });
  expect(useGame.getState().outcomeDismissed).toBe(true);
});

it("clears my order errors and Ready when the next turn's view arrives", () => {
  const socket = joinReadyWithRejectedOrder();
  socket.push({ type: 'view', view: { ...view, turn: view.turn + 1 } });
  expect(useGame.getState().ready).toEqual([false]);
  expect(useGame.getState().errors).toEqual([[]]);
  expect(useGame.getState().orders).toEqual([[]]);
});

it('keeps why a running game was disconnected apart from later notices, until the player rejoins', () => {
  useGame.getState().joinSeat(0, 'Ana');
  const socket = Socket.instances[0];
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  (socket as unknown as { onclose(ev: { code: number; reason: string }): void }).onclose({ code: 1013, reason: 'too many connections from one address' });
  expect(useGame.getState().net).toMatchObject({ conn: 'closed', closedReason: MSG_TOO_MANY_WINDOWS });
  expect(useGame.getState().error).toBeNull();
  useGame.setState({ error: 'No route to that tile.' });
  expect(useGame.getState().net?.closedReason).toBe(MSG_TOO_MANY_WINDOWS);
  useGame.getState().rejoinOnline();
  expect(useGame.getState().net).toMatchObject({ conn: 'connecting', closedReason: null });
});
