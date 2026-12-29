import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGame } from './store';
import { FakeSocket } from './test/fakeSocket';
import { withWorldAges } from './test/vpV2Fixture';
import type { Event, PlayerView } from './types';

const view = (turn: number): PlayerView => ({
  turn, me: 1, team: 0, units: [], cities: [], players: [], finished: false,
}) as unknown as PlayerView;

describe('online order reconciliation in the store', () => {
  let sockets: FakeSocket[];

  beforeEach(() => {
    vi.useFakeTimers();
    const storage = new Map([['legatum.lan.seat', JSON.stringify({ seat: 1, name: 'Ben', gameId: 'g1', token: 'seat-token', room: '' })]]);
    vi.stubGlobal('sessionStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => storage.set(key, value),
      removeItem: (key: string) => storage.delete(key),
    });
    sockets = [];
    vi.stubGlobal('WebSocket', class extends FakeSocket {
      constructor(url: string) {
        super(url);
        sockets.push(this);
      }
    });
    useGame.setState(useGame.getInitialState(), true);
    const status = { mode: 'server' as const, has_game: true, turn: 5, seats: [], is_local: false };
    useGame.setState({ net: { status, mySeat: null, seats: [], conn: 'closed' } });
    useGame.getState().joinSeat(1, 'Ben');
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(5) });
    useGame.getState().editOrders(() => [{ type: 'RangedAttack', unit: 4, target: { q: 2, r: 3 } }]);
  });

  afterEach(() => {
    useGame.getState().leaveOnline();
    useGame.setState(useGame.getInitialState(), true);
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  const reconnect = (gameId: string, turn: number) => {
    sockets[0].drop();
    vi.advanceTimersByTime(500);
    sockets[1].open();
    sockets[1].push({ type: 'welcome', seat: 1, game_id: gameId, orders: gameId === 'g1' && turn === 5 ? useGame.getState().orders[0] : [] });
    expect(sockets[1].types()).toEqual(['join']);
    sockets[1].push({ type: 'view', view: view(turn) });
  };

  const playerView = (turn: number) => ({
    ...view(turn),
    players: [1, 2].map((id) => ({ id, team: id - 1, alive: true, vp_sources: [], faction: id === 1 ? 'Rome' : 'Egypt' })),
    diplomacy: { met: [], strangers: [1], relations: [] },
  }) as unknown as PlayerView;
  const loss: Event = { type: 'UnitDestroyed', unit: 7, owner: 1, unit_kind: 'Spearman', at: { q: 2, r: 2 } };
  const recover = (next: PlayerView, events: Event[], {
    game = 'g1', observer = false, reportTurn = next.turn, seat = 1,
  } = {}) => {
    useGame.getState().rejoinOnline();
    const socket = sockets.at(-1)!;
    socket.open();
    const last_turn = { turn: reportTurn, events, hash: 'masked', finished: false, winner: null };
    socket.push({ type: 'welcome', seat, game_id: game, orders: [], last_turn });
    socket.push({ type: 'view', view: next, observer });
    return useGame.getState();
  };

  it.each([6, 8])('opens missed losses once on turn %i even if the live view never arrived', (turn) => {
    sockets[0].push({ type: 'turn', turn, events: [loss], hash: 'masked', finished: false, winner: null });
    const state = recover(playerView(turn), [loss]);
    expect(state).toMatchObject({ reportOpen: true, anim: null, fights: null, report: { moments: [[]], alarms: [[]] } });
    state.set({ reportOpen: false });
    expect(recover(playerView(turn), [loss]).reportOpen).toBe(false);
  });

  it('opens the game report, not the missed turn, when the host ended the game while you were away', () => {
    useGame.setState({ orders: [[{ type: 'SleepUnit', unit: 7 }]], outcomeDismissed: true });
    const state = recover({ ...playerView(6), finished: true, ended_early: true }, [loss]);
    expect(state).toMatchObject({ outcomeStage: 'report', outcomeDismissed: false, reportOpen: false, orders: [[]] });
    expect(state.reportHistory).toHaveLength(1);
  });

  it.each(['reload', 'replacement', 'stale', 'watching', 'was watching', 'eliminated', 'was eliminated', 'changed player', 'changed seat'])('leaves losses manual or absent on %s', (reason) => {
    if (reason === 'reload') {
      useGame.getState().leaveOnline();
      useGame.getState().joinSeat(1, 'Ben');
    }
    if (reason === 'was watching') sockets[0].push({ type: 'view', view: playerView(5), observer: true });
    if (reason === 'was eliminated') {
      const old = playerView(5);
      old.players[0].alive = false;
      sockets[0].push({ type: 'view', view: old });
    }
    const next = playerView(6);
    if (reason === 'eliminated') next.players[0].alive = false;
    if (reason === 'changed player') next.me = 2;
    const state = recover(next, [loss], {
      game: reason === 'replacement' ? 'g2' : 'g1',
      observer: reason === 'watching',
      reportTurn: reason === 'stale' ? 5 : 6,
      seat: reason === 'changed seat' ? 2 : 1,
    });
    expect(state.reportOpen).toBe(false);
    expect(!!state.report).toBe(reason !== 'stale');
  });

  it.each([6, 8])('names disbanded units only across adjacent views on turn %i', (turn) => {
    const old = playerView(5);
    old.units = [{ id: 7, owner: 1, kind: 'Spearman', pos: loss.at } as PlayerView['units'][number]];
    sockets[0].push({ type: 'view', view: old });
    const state = recover(playerView(turn), [{ type: 'UnitDisbanded', unit: 7, owner: 1, reason: 'Disbanded by order' }]);
    expect(state.report?.lines[0][0].text).toBe(turn === 6 ? 'Your Spearman was disbanded' : 'Your unit was disbanded');
    expect(state.reportOpen).toBe(false);
  });

  it('keeps unmet empires anonymous on an adjacent turn', () => {
    const state = recover(playerView(6), [{ ...loss, owner: 2 }]);
    expect(state.report?.lines[0][0].text).toMatch(/an unknown empire/i);
    expect(state.reportOpen).toBe(false);
  });

  it.each([[6, true], [6, false], [8, false]] as const)('reports payable cards on turn %i only with a proven change (%s)', (turn, changed) => {
    const old = withWorldAges(playerView(5));
    if (changed) old.objective_progress[0].ready = false;
    sockets[0].push({ type: 'view', view: old });
    const state = recover(withWorldAges(playerView(turn)), [{ type: 'UnitMoved', unit: 7, owner: 1, from: { q: 1, r: 2 }, to: loss.at }]);
    expect(state.report?.lines[0].filter((l) => l.text.includes('You can pay'))).toHaveLength(changed ? 1 : 0);
    expect(state.reportOpen).toBe(changed);
  });

  it.each([false, true])('restores a filtered report and staged orders without live playback (reload=%s)', (reload) => {
    if (reload) {
      useGame.getState().leaveOnline();
      useGame.getState().joinSeat(1, 'Ben');
    } else {
      sockets[0].drop();
      vi.advanceTimersByTime(500);
    }
    const socket = sockets.at(-1)!;
    socket.open();
    const orders = [{ type: 'SleepUnit' as const, unit: 4 }];
    const events = [{ type: 'OrderFailed' as const, player: 1, reason: 'Blocked' }];
    const last_turn = { turn: 8, events, hash: 'masked', finished: false, winner: null };
    socket.push({ type: 'welcome', seat: 1, game_id: 'g1', orders, last_turn });
    socket.push({ type: 'view', view: view(8) });
    const state = useGame.getState();
    expect(state.report).toMatchObject({ turn: 7, events: [events], hash: 'masked' });
    expect(state.report?.lines[0]).toHaveLength(1);
    expect(state.reportHistory).toEqual([state.report]);
    expect(state.orders).toEqual([orders]);
    expect(state.anim).toBeNull();

    socket.drop();
    vi.advanceTimersByTime(500);
    const again = sockets.at(-1)!;
    again.open();
    again.push({ type: 'welcome', seat: 1, game_id: 'g1', orders, last_turn });
    again.push({ type: 'view', view: view(8) });
    expect(useGame.getState().report).toBe(state.report);
    expect(useGame.getState().reportHistory).toHaveLength(1);
  });

  it.each([
    { gameId: 'g1', turn: 6, reason: 'a missed turn' },
    { gameId: 'g2', turn: 5, reason: 'a replacement game at the same turn' },
  ])('clears UI orders and validation after $reason, even without a turn message', ({ gameId, turn }) => {
    sockets[0].push({ type: 'validation', errors: [{ index: 0, message: 'old validation' }] });
    useGame.getState().toggleReady();
    useGame.getState().select({ kind: 'unit', id: 4 });
    useGame.getState().setMode('ranged');

    reconnect(gameId, turn);
    const state = useGame.getState();
    expect(state.views?.[0].turn).toBe(turn);
    expect(state.orders).toEqual([[]]);
    expect(state.errors).toEqual([[]]);
    expect(state.ready).toEqual([false]);
    expect(state.selection).toBeNull();
    expect(state.mode).toBe('normal');
    state.toggleReady();
    expect(sockets[1].sent.slice(1)).toEqual([
      { type: 'ready', game_id: gameId, turn, ready: true },
    ]);
  });

  it('restores retained UI orders when the game and turn are unchanged', () => {
    const orders = useGame.getState().orders;
    reconnect('g1', 5);
    expect(useGame.getState().orders).toEqual(orders);
    expect(sockets[1].types()).toEqual(['join']);
  });

  it('sends an empty list before Ready when all UI orders were cancelled offline', () => {
    sockets[0].drop();
    useGame.getState().editOrders(() => []);
    vi.advanceTimersByTime(500);
    sockets[1].open();
    sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [{ type: 'RangedAttack', unit: 4, target: { q: 2, r: 3 } }] });
    useGame.getState().toggleReady();
    expect(useGame.getState().ready[0]).toBe(false);
    expect(sockets[1].types()).toEqual(['join']);
    sockets[1].push({ type: 'view', view: view(5) });
    expect(sockets[1].sent.at(-1)).toEqual({ type: 'orders', game_id: 'g1', turn: 5, orders: [] });
    useGame.getState().toggleReady();
    expect(sockets[1].sent.slice(1)).toEqual([
      { type: 'orders', game_id: 'g1', turn: 5, orders: [] },
      { type: 'ready', game_id: 'g1', turn: 5, ready: true },
    ]);
    expect(useGame.getState().orders).toEqual([[]]);
  });
});
