import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MSG_STILL_TOO_FAST, MSG_TOO_FAST, MSG_TOO_MANY_WINDOWS, RemoteClient, TURN_VIEW_TIMEOUT_MS, fetchStatus, hostGame, keptSeat, rememberSeat, rememberedSeat, rememberedSeatFor, roomOfWsUrl, setLocalEndpoint, setServerBase } from './remote';
import { FakeSocket } from './test/fakeSocket';
import type { Order, PlayerView } from './types';

const view = (turn: number): PlayerView => ({ turn, me: 1, team: 0 }) as unknown as PlayerView;

function setup() {
  const sockets: FakeSocket[] = [];
  const client = new RemoteClient(1, 'Ben', 'ws://host/ws', (url) => {
    const s = new FakeSocket(url);
    sockets.push(s);
    return s;
  });
  client.token = 'seat-token';
  const log: string[] = [];
  client.on({
    view: (v, t) => log.push(`view ${v.turn}${t ? ` after turn ${t.turn} (${t.events.length} events)` : ''}`),
    seats: (s) => log.push(`seats ${s.length}`),
    validation: (e) => log.push(`validation ${e.length}`),
    forecast: () => log.push('forecast'),
    connection: (c) => log.push(`conn ${c}`),
    error: (m) => log.push(`error ${m}`),
  });
  return { client, sockets, log };
}

describe('RemoteClient', () => {
  it('asks the host "What would it take?" only when its welcome offers it, caches replies by id, and supports retry', () => {
    vi.useFakeTimers();
    try {
      const { client, sockets, log } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[0].push({ type: 'view', view: view(4) });
      expect(client.dealQuoteCapabilities()).toEqual({ deals: false, gpt: false, trade: false, teammates: false });
      expect(client.dealQuote(1, 4, 'Peace')).toEqual({ status: 'unsupported' });

      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [], deal_quotes: true });
      sockets[0].push({ type: 'view', view: view(4) });
      expect(client.dealQuoteCapabilities()).toEqual({ deals: true, gpt: false, trade: false, teammates: false });
      expect(client.dealQuote(1, 4, 'Peace')).toEqual({ status: 'asking' });
      // Deduplicates in-flight queries.
      expect(client.dealQuote(1, 4, 'Peace')).toEqual({ status: 'asking' });
      const ask = sockets[0].sent.at(-1)!;
      expect(ask).toMatchObject({ type: 'deal_quote', to: 4, kind: 'Peace' });
      sockets[0].push({ type: 'deal_quote', req_id: (ask.req_id as number) + 99, quote: { acceptable: false, gold: 0, affordable: false } });
      expect(client.dealQuote(1, 4, 'Peace')).toEqual({ status: 'asking' });
      sockets[0].push({ type: 'deal_quote', req_id: ask.req_id as number, quote: { acceptable: true, gold: 80, affordable: true } });
      expect(client.dealQuote(1, 4, 'Peace')).toEqual({ status: 'done', value: { acceptable: true, gold: 80, affordable: true } });
      expect(log).toContain('forecast');

      expect(client.dealQuote(1, 4, 'Trade', 0, [], -3)).toEqual({ status: 'unsupported' });
      expect(client.dealQuote(1, 4, 'Peace', 2)).toEqual({ status: 'unsupported' });
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [], deal_quotes: true, deal_quote_gpt: true, deal_quote_trade: true, deal_quote_teammates: true });
      sockets[0].push({ type: 'view', view: view(4) });
      expect(client.dealQuoteCapabilities()).toEqual({ deals: true, gpt: true, trade: true, teammates: true });
      expect(client.dealQuote(1, 4, 'Trade', 0, [{ resource: 'Iron', amount: 1 }], -3)).toEqual({ status: 'asking' });
      const request = sockets[0].sent.at(-1)!;
      expect(request).toMatchObject({
        type: 'deal_quote', to: 4, kind: 'Trade', resources: [{ resource: 'Iron', amount: 1 }], food_per_turn: -3,
      });
      sockets[0].push({ type: 'deal_quote', req_id: request.req_id as number, quote: { acceptable: true, gold: 3, affordable: true } });
      expect(client.dealQuote(1, 4, 'Trade', 0, [{ resource: 'Iron', amount: 1 }], -3)).toEqual({
        status: 'done',
        value: { acceptable: true, gold: 3, affordable: true },
      });

      expect(client.dealQuote(1, 4, 'Alliance')).toEqual({ status: 'asking' });
      const silentReq = sockets[0].sent.at(-1)!.req_id as number;
      vi.advanceTimersByTime(8000);
      expect(client.dealQuote(1, 4, 'Alliance')).toEqual({ status: 'no_reply' });
      // Retry re-asks cleanly and clears the cached timeout.
      expect(client.dealQuote(1, 4, 'Alliance', 0, [], 0, true)).toEqual({ status: 'asking' });
      const retryReq = sockets[0].sent.at(-1)!.req_id as number;
      expect(retryReq).not.toBe(silentReq);
      sockets[0].push({ type: 'deal_quote', req_id: retryReq, quote: { acceptable: true, gold: 15, affordable: true } });
      expect(client.dealQuote(1, 4, 'Alliance')).toEqual({ status: 'done', value: { acceptable: true, gold: 15, affordable: true } });

      expect(client.dealQuote(1, 4, 'OpenBorders')).toEqual({ status: 'asking' });
      sockets[0].close();
      expect(client.dealQuoteCapabilities()).toEqual({ deals: false, gpt: false, trade: false, teammates: false });
      expect(client.dealQuote(1, 4, 'OpenBorders')).toEqual({ status: 'no_reply' });
    } finally {
      vi.useRealTimers();
    }
  });

  it('normalizes retired orders and drops unknown kinds from a server snapshot', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [
      { type: 'HealUnit', unit: 3 }, { type: 'FutureOrder', unit: 4 },
    ] as never });
    sockets[0].push({ type: 'view', view: view(4) });
    expect(client.pendingOrders()).toEqual([{ type: 'SleepUnit', unit: 3 }]);
    expect(warn).toHaveBeenCalledWith('Dropped unknown order kind: FutureOrder');
    warn.mockRestore();
  });

  it('binds orders and readiness to the last complete game/turn view', () => {
    const { client, sockets } = setup();
    client.connect();
    const socket = sockets[0];
    socket.open();
    socket.push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    socket.push({ type: 'view', view: view(4) });
    const orders = [{ type: 'SleepUnit' as const, unit: 4 }];
    client.syncOrders(orders);
    client.setReady(true);
    expect(socket.sent.slice(-2)).toEqual([
      { type: 'orders', game_id: 'g1', turn: 4, revision: expect.any(Number), orders },
      { type: 'ready', game_id: 'g1', turn: 4, ready: true },
    ]);
    socket.push({ type: 'turn', turn: 5, events: [], hash: '123', finished: false, winner: null });
    const sent = socket.sent.length;
    client.syncOrders([]);
    expect(client.setReady(true)).toBe(false);
    expect(socket.sent).toHaveLength(sent);
    socket.push({ type: 'view', view: view(5) });
    client.syncOrders(orders);
    client.setReady(false);
    expect(socket.sent.slice(-2)).toEqual([
      { type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders },
      { type: 'ready', game_id: 'g1', turn: 5, ready: false },
    ]);
  });

  it('attaches optional guest workload on Ready=true and omits it on Ready=false', () => {
    const { client, sockets } = setup();
    client.connect();
    const socket = sockets[0];
    socket.open();
    socket.push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    socket.push({ type: 'view', view: view(4) });
    const summary1 = {
      clicks: 3, taps: 0, key_presses: 1, city_inputs: 1, unit_inputs: 1, map_inputs: 1, report_inputs: 0,
      city_opens: 1, order_edits: 2, production_edits: 0, purchase_edits: 0, unit_edits: 1,
      skips: 0, cancellations: 0, invalid_edits: 0, end_turn_prompts: 0, cities: 2, units: 3, automated_orders: 0,
      decisions: { builds: 0, purchases: 0, units: 1, attacks: 0, research: 1, diplomacy: 0, missions: 0, strategy: 0 },
    };
    const summary2 = { ...summary1, clicks: 5, order_edits: 3 };
    expect(client.setReady(true, { active_seconds: 14, workload: summary1 })).toBe(true);
    expect(client.setReady(false, { active_seconds: 14, workload: summary1 })).toBe(true);
    expect(client.setReady(true, { active_seconds: 22, workload: summary2 })).toBe(true);
    expect(socket.sent.slice(-3)).toEqual([
      { type: 'ready', game_id: 'g1', turn: 4, ready: true, active_seconds: 14, workload: summary1 },
      { type: 'ready', game_id: 'g1', turn: 4, ready: false },
      { type: 'ready', game_id: 'g1', turn: 4, ready: true, active_seconds: 22, workload: summary2 },
    ]);
  });

  beforeEach(() => {
    vi.useFakeTimers();
    setLocalEndpoint(null);
    setServerBase('');
    const store = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => store.set(k, v),
      removeItem: (k: string) => store.delete(k),
    });
  });
  afterEach(() => {
    vi.useRealTimers();
    setLocalEndpoint(null);
    setServerBase('');
    vi.unstubAllGlobals();
  });

  it('joins its seat on open and caches the view', () => {
    const { client, sockets, log } = setup();
    client.connect();
    expect(sockets).toHaveLength(1);
    expect(sockets[0].url).toBe('ws://host/ws');
    sockets[0].open();
    expect(sockets[0].sent[0]).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' });
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    expect(client.state).toBe('connecting');
    expect(client.hasView()).toBe(false);
    sockets[0].push({ type: 'view', view: view(1) });
    expect(client.view().turn).toBe(1);
    expect(client.state).toBe('open');
    expect(log).toContain('conn open');
    expect(log).toContain('view 1');
    expect(JSON.parse(sessionStorage.getItem('legatum.lan.seat')!)).toEqual({ seat: 1, name: 'Ben', gameId: 'g1', token: 'seat-token', room: 'http://host' });
  });

  it('derives the credential room from the socket URL', () => {
    expect(roomOfWsUrl('wss://r/rooms/a/ws')).toBe('https://r/rooms/a');
    expect(roomOfWsUrl('ws://host/ws')).toBe('http://host');
    expect(roomOfWsUrl('/ws')).toBe('');
  });

  it('matches legacy seat credentials only to the in-tab host room', () => {
    const saved = { seat: 1, name: 'Ben', gameId: 'g1', token: 'legacy-token' };
    rememberSeat(saved);
    expect(rememberedSeatFor('')).toEqual(saved);
    expect(rememberedSeatFor('https://relay.test/rooms/a')).toBeNull();
  });

  it('does not send a saved relay credential to a different room', () => {
    rememberSeat({ seat: 1, name: 'Ben', gameId: 'g1', token: 'secret', room: 'https://relay.test/rooms/a' });
    setServerBase('https://relay.test/rooms/b');
    const socket = new FakeSocket('wss://relay.test/rooms/b/ws');
    const client = new RemoteClient(1, 'Ben', socket.url, () => socket);
    expect(client.token).toBeNull();
    client.connect();
    socket.open();
    expect(socket.types()).not.toContain('join');
    expect(socket.sent.some((frame) => JSON.stringify(frame).includes('secret'))).toBe(false);
    client.disconnect(false);
  });

  it('reuses a saved relay credential only in its own room', () => {
    rememberSeat({ seat: 1, name: 'Ben', gameId: 'g1', token: 'secret', room: 'https://relay.test/rooms/a' });
    const socket = new FakeSocket('wss://relay.test/rooms/a/ws');
    const client = new RemoteClient(1, 'Ben', socket.url, () => socket);
    client.connect();
    socket.open();
    expect(socket.sent).toContainEqual({ type: 'join', seat: 1, name: 'Ben', token: 'secret' });
    client.disconnect(false);
  });

  it('keeps a newly issued credential under its socket room, not the selected server base', () => {
    const values = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    });
    setServerBase('https://relay.test/rooms/other');
    const socket = new FakeSocket('ws://host/ws');
    const client = new RemoteClient(1, 'Ben', socket.url, () => socket);
    client.connect();
    socket.open();
    socket.push({ type: 'seat_token', seat: 1, game_id: 'g1', token: 'issued-token' });
    expect(rememberedSeat()?.room).toBe('http://host');
    expect(keptSeat('http://host')).toMatchObject({ token: 'issued-token' });
    client.disconnect(false);
  });

  it('scopes credentials to the in-tab host when the default factory routes there', () => {
    setServerBase('https://relay.test/rooms/guest');
    const socket = new FakeSocket('ws://in-tab/ws');
    setLocalEndpoint({
      fetch: async () => ({ ok: true, status: 200, text: async () => '' }),
      socket: () => socket,
    });
    const client = new RemoteClient(1, 'Ben');
    client.connect();
    socket.open();
    socket.push({ type: 'seat_token', seat: 1, game_id: 'g1', token: 'host-token' });
    expect(rememberedSeat()).toMatchObject({ seat: 1, token: 'host-token', room: '' });
    expect(rememberedSeatFor('')).toMatchObject({ token: 'host-token' });
    client.disconnect(false);
  });

  it('claims a fresh direct-game seat once, then uses the credential after reconnect and reload', () => {
    const { client, sockets } = setup();
    client.token = null;
    client.connect(); sockets[0].open();
    expect(sockets[0].sent).toEqual([{ type: 'game_take', seat: 1 }]);
    sockets[0].push({ type: 'seat_token', seat: 1, game_id: 'g1', token: 'issued-token' });
    expect(sockets[0].sent.at(-1)).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'issued-token' });
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].drop(); vi.advanceTimersByTime(500); sockets[1].open();
    expect(sockets[1].sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'issued-token' }]);
    client.disconnect(false);
    const socket = new FakeSocket('ws://host/ws');
    const reload = new RemoteClient(1, 'Ben', socket.url, () => socket);
    reload.connect(); socket.open();
    expect(socket.sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'issued-token' }]);
    reload.disconnect();
  });

  it('does not use another seat or unhanded-off room credential for a game join', () => {
    sessionStorage.setItem('legatum.lan.seat', JSON.stringify({ seat: 3, name: 'Ben', token: 'secret', room: 'http://host', roomId: 'r1' }));
    expect(new RemoteClient(1, 'Ben', 'ws://host/ws').token).toBeNull();
    expect(new RemoteClient(3, 'Ben', 'ws://host/ws').token).toBeNull();
  });

  it('the host\'s tab only reassigns a rejected credential on an explicit reclaim, never during reconnect', () => {
    const { client, sockets } = setup();
    Object.assign(client, { room: '' }); // The in-tab host's own seat.
    client.connect(); sockets[0].open();
    sockets[0].push({ type: 'error', code: 'invalid_seat_credential', message: 'Invalid seat credential.' });
    sockets[0].drop(); vi.advanceTimersByTime(500); sockets[1].open();
    expect(sockets[1].sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' }]);
    client.reclaimSeat(); sockets[2].open();
    expect(sockets[2].sent).toEqual([{ type: 'game_take', seat: 1 }]);
    // If the new credential never arrives, reconnect must not rotate it again.
    sockets[2].drop(); vi.advanceTimersByTime(500); sockets[3].open();
    expect(sockets[3].sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' }]);
    client.reclaimSeat(); sockets[4].open();
    sockets[4].push({ type: 'seat_token', seat: 1, game_id: 'restarted', token: 'fresh-token' });
    expect(sockets[4].sent.at(-1)).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'fresh-token' });
    expect(JSON.parse(sessionStorage.getItem('legatum.lan.seat')!).token).toBe('fresh-token');
    sockets[4].drop(); vi.advanceTimersByTime(500); sockets[5].open();
    expect(sockets[5].sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'fresh-token' }]);
    client.disconnect();
  });

  describe('a seat the host has taken back', () => {
    const room = 'https://relay.test/rooms/a';
    const seat = { seat: 1, name: 'Ben', gameId: 'g1', token: 'dead-token', room };
    beforeEach(() => {
      const values = new Map<string, string>();
      vi.stubGlobal('localStorage', {
        getItem: (key: string) => values.get(key) ?? null,
        setItem: (key: string, value: string) => values.set(key, value),
        removeItem: (key: string) => values.delete(key),
      });
      rememberSeat(seat);
    });
    const rejoin = () => {
      const sockets: FakeSocket[] = [];
      const client = new RemoteClient(1, 'Ben', 'wss://relay.test/rooms/a/ws', (url) => (sockets.push(new FakeSocket(url)), sockets.at(-1)!));
      client.connect(); sockets[0].open();
      expect(sockets[0].sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'dead-token' }]);
      return { client, sockets };
    };

    it.each(['removed', 'invalid_seat_credential'])('is forgotten by the tab and the device on "%s", and never retried', (code) => {
      const { client, sockets } = rejoin();
      sockets[0].push({ type: 'error', code, message: 'No.' });
      expect(rememberedSeat()).toBeNull();
      expect(keptSeat(room)).toBeNull();
      expect(client.state).toBe('closed');
      vi.advanceTimersByTime(60_000);
      expect(sockets).toHaveLength(1);
      // Once the host opens the seat, the player claims it like anyone else.
      client.rejoin(); sockets[1].open();
      expect(sockets[1].sent).toEqual([{ type: 'game_take', seat: 1 }]);
      client.disconnect();
    });

    it('leaves a newer seat another tab has kept', () => {
      const { sockets } = rejoin();
      const newer = { room, seat: 2, name: 'Ben', token: 'newer-token' };
      localStorage.setItem('legatum.online.kept-seat', JSON.stringify(newer));
      sockets[0].push({ type: 'error', code: 'invalid_seat_credential', message: 'No.' });
      expect(keptSeat(room)).toEqual(newer);
    });

    it('stays kept after an ordinary refusal', () => {
      const { client, sockets } = rejoin();
      sockets[0].push({ type: 'error', code: 'bad_request', message: 'No.' });
      expect(keptSeat(room)).toMatchObject({ token: 'dead-token' });
      client.disconnect();
    });
  });

  it('does not repeat an initial claim automatically when its credential acknowledgment is lost', () => {
    const { client, sockets } = setup();
    client.token = null;
    client.connect(); sockets[0].open();
    expect(sockets[0].types()).toEqual(['game_take']);
    sockets[0].drop(); vi.advanceTimersByTime(500); sockets[1].open();
    expect(sockets[1].sent).toEqual([]);
    client.rejoin(); sockets[2].open();
    expect(sockets[2].types()).toEqual(['game_take']);
    client.disconnect();
  });

  it('sends orders (deduplicated) and reports validation asynchronously', () => {
    const { client, sockets, log } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(1) });
    const orders = [{ type: 'SleepUnit' as const, unit: 4 }];
    client.syncOrders(orders);
    expect(client.validate(1, orders)).toEqual([]);
    client.syncOrders(orders); // unchanged: not re-sent
    expect(sockets[0].types().filter((t) => t === 'orders')).toHaveLength(1);
    sockets[0].push({ type: 'validation', errors: [{ index: 0, message: 'unit 4 does not exist' }] });
    expect(log).toContain('validation 1');
    expect(client.validate(1, orders)).toEqual([{ index: 0, message: 'unit 4 does not exist' }]);
    client.setReady(true);
    expect(sockets[0].sent.at(-1)).toEqual({ type: 'ready', game_id: 'g1', turn: 1, ready: true });
  });

  it('a new turn forgets orders still awaiting validation, so the next reply matches the new turn\'s list', () => {
    const { client, sockets } = setup();
    const replied: unknown[] = [];
    client.on({ validation: (_errors, orders) => replied.push(orders) });
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(1) });
    client.syncOrders([{ type: 'SleepUnit', unit: 4 }]);
    // The turn resolves before the host reads that list; the host drops a frame for a past turn.
    sockets[0].push({ type: 'turn', turn: 2, events: [], hash: '1', finished: false, winner: null });
    sockets[0].push({ type: 'view', view: view(2) });
    const next = [{ type: 'SleepUnit' as const, unit: 5 }];
    client.syncOrders(next);
    sockets[0].push({ type: 'validation', errors: [] });
    expect(replied).toEqual([next]);
  });

  it('matches an answer to its list by revision, and by turn of sending when the host is older', () => {
    const { client, sockets } = setup();
    const judged: unknown[] = [], replied: unknown[] = [];
    client.on({ judged: (_errors, orders, next) => judged.push([orders, next]), validation: (_errors, orders) => replied.push(orders) });
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(1) });
    const list = (unit: number) => [{ type: 'SleepUnit' as const, unit }];
    const send = (unit: number) => { client.syncOrders(list(unit)); return sockets[0].sent.at(-1)!.revision as number; };
    const answer = (revision?: number) => sockets[0].push({ type: 'validation', errors: [], ...(revision === undefined ? {} : { revision }) });
    const [one, two, three] = [send(1), send(2), send(3)];
    expect(new Set([one, two, three]).size).toBe(3);
    answer(one); // a newer list is still on its way
    answer(one); // repeated
    answer(three); // the answer to the second is lost
    answer(two); // and then comes late
    expect(judged).toEqual([[list(1), true], [list(3), false]]);
    expect(replied).toEqual([list(3)]);
    send(4);
    send(5);
    answer();
    answer();
    expect(judged.slice(2)).toEqual([[list(4), true], [list(5), true]]);
    expect(replied.slice(1)).toEqual([list(5)]);
  });

  const list = (unit: number) => [{ type: 'SleepUnit' as const, unit }];
  /** Joined on turn 1, with every verdict recorded. */
  const joined = () => {
    const game = setup(), judged: unknown[] = [];
    game.client.on({ judged: (errors, orders) => judged.push([errors.length, orders]) });
    game.client.connect();
    game.sockets[0].open();
    game.sockets[0].push({ type: 'seat_token', seat: 1, token: 'seat', game_id: 'g1' });
    const welcome = (orders: Order[] = [], turn = 1) => {
      game.sockets.at(-1)!.push({ type: 'welcome', seat: 1, game_id: 'g1', orders });
      game.sockets.at(-1)!.push({ type: 'view', view: view(turn) });
    };
    welcome();
    return { ...game, judged, welcome };
  };

  it('an older host\'s answer after an error is never given to another list, and a new connection or turn clears the doubt', () => {
    const { client, sockets, judged, welcome } = joined();
    const answer = (errors: { index: number; message: string }[] = []) => sockets.at(-1)!.push({ type: 'validation', errors });
    // With one list waiting there is no doubt.
    client.syncOrders(list(1));
    sockets[0].push({ type: 'error', message: 'unrelated' });
    answer();
    expect(judged).toEqual([[0, list(1)]]);
    client.syncOrders(list(2));
    sockets[0].push({ type: 'error', message: 'unrelated' });
    client.syncOrders(list(3));
    answer([{ index: 0, message: 'about the second' }]);
    answer();
    expect(judged).toHaveLength(1);
    expect(client.validate(1, list(3))).toEqual([]);
    client.rejoin();
    sockets[1].open();
    welcome(list(3));
    client.syncOrders(list(4));
    answer();
    expect(judged.slice(1)).toEqual([[0, list(4)]]);
    client.syncOrders(list(5));
    sockets[1].push({ type: 'error', message: 'unrelated' });
    client.syncOrders(list(6));
    sockets[1].push({ type: 'view', view: view(2) });
    client.syncOrders(list(7));
    answer();
    expect(judged.slice(2)).toEqual([[0, list(7)]]);
  });

  it('an error between numbered answers changes nothing', () => {
    const { client, sockets, judged } = joined();
    client.syncOrders(list(1));
    const revision = sockets[0].sent.at(-1)!.revision as number;
    sockets[0].push({ type: 'error', message: 'unrelated' });
    client.syncOrders(list(2));
    sockets[0].push({ type: 'validation', revision, errors: [{ index: 0, message: 'no' }] });
    sockets[0].push({ type: 'validation', revision: revision + 1, errors: [] });
    expect(judged).toEqual([[1, list(1)], [0, list(2)]]);
  });

  it.each([[false, [5]], [true, [9]]])('reconnecting to a silent host sends the unanswered orders again, unless another window takes the seat (taken: %s)', (taken, kept) => {
    const { client, sockets, welcome } = joined();
    client.syncOrders(list(5));
    client.rejoin();
    sockets[1].open();
    if (taken) {
      sockets[1].push({ type: 'error', code: 'seat_taken', message: 'taken' });
      client.rejoin();
      sockets[2].open();
    }
    welcome(list(9)); // What the host holds: its own copy never got ours.
    expect(client.pendingOrders()).toEqual(list(kept[0]!));
    expect(sockets.at(-1)!.types().includes('orders')).toBe(!taken);
  });

  it('validation previews cannot overwrite orders, clear errors or send an online message', () => {
    const { client, sockets } = setup();
    client.connect(); sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(1) });
    const orders = [{ type: 'SleepUnit' as const, unit: 4 }];
    client.syncOrders(orders);
    const errors = [{ index: 0, message: 'unit 4 does not exist' }];
    sockets[0].push({ type: 'validation', errors });
    const sent = sockets[0].sent.length;
    expect(client.validate(1, [{ type: 'BuyItem', city: 7, item: { kind: 'Unit', unit: 'Spearman' } }])).toEqual([]);
    expect(client.pendingOrders()).toEqual(orders);
    expect(client.validate(1, orders)).toEqual(errors);
    expect(sockets[0].sent).toHaveLength(sent);
  });

  it('requests forecasts once and serves them from the cache', () => {
    const { client, sockets, log } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(3) });
    const target = { q: 2, r: 5 };
    expect(client.forecast(1, 9, target, 'Melee')).toBeNull();
    expect(client.forecast(1, 9, target, 'Melee')).toBeNull();
    const reqs = sockets[0].sent.filter((m) => m.type === 'forecast');
    expect(reqs).toEqual([{ type: 'forecast', req_id: 1, unit: 9, target, mode: 'Melee' }]);
    const fc = {
      attacker_strength: { total: 20, parts: [] },
      defender_strength: { total: 10, parts: [] },
      win_chance: 60,
      loss_chance: 0,
      expected_damage_to_attacker: 20,
      expected_damage_to_defender: 45,
      attacker_hp: 100,
      defender_hp: 60,
      ranged: false,
    } as const;
    sockets[0].push({ type: 'forecast', req_id: 1, forecast: { ...fc, attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 10, parts: [] } } });
    expect(log).toContain('forecast');
    expect(client.forecast(1, 9, target, 'Melee')?.win_chance).toBe(60);
    // Changing attack mode at the same hex must request and cache a different forecast.
    expect(client.forecast(1, 9, target, 'Ranged')).toBeNull();
    expect(client.forecast(1, 9, target, 'Ranged')).toBeNull();
    expect(sockets[0].sent.filter((m) => m.type === 'forecast')).toEqual([
      { type: 'forecast', req_id: 1, unit: 9, target, mode: 'Melee' },
      { type: 'forecast', req_id: 2, unit: 9, target, mode: 'Ranged' },
    ]);
    sockets[0].push({ type: 'forecast', req_id: 2, forecast: { ...fc, attacker_strength: { total: 15, parts: [] }, defender_strength: { total: 10, parts: [] }, expected_damage_to_attacker: 0, ranged: true } });
    expect(client.forecast(1, 9, target, 'Ranged')?.expected_damage_to_attacker).toBe(0);
    expect(client.forecast(1, 9, target, 'Melee')?.expected_damage_to_attacker).toBe(20);
    // A new view clears the cache.
    sockets[0].push({ type: 'view', view: view(4) });
    expect(client.forecast(1, 9, target, 'Melee')).toBeNull();
    expect(client.forecast(1, 9, target, 'Ranged')).toBeNull();
  });

  it.each([1, 4])('labels resolved turn %i separately from the next planning view and resets orders', (resolvedTurn) => {
    const { client, sockets, log } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(resolvedTurn) });
    client.syncOrders([{ type: 'SleepUnit', unit: 4 }]);
    const delivered = log.length;
    sockets[0].push({
      type: 'turn',
      turn: resolvedTurn + 1,
      events: [{ type: 'TechResearched', player: 1, tech: 'Currency' }],
      hash: '123',
      finished: false,
      winner: null,
    });
    expect(client.lastTurn?.turn).toBe(resolvedTurn);
    expect(log).toHaveLength(delivered);
    sockets[0].push({ type: 'view', view: view(resolvedTurn + 1) });
    expect(client.view().turn).toBe(resolvedTurn + 1);
    expect(log.at(-1)).toBe(`view ${resolvedTurn + 1} after turn ${resolvedTurn} (1 events)`);
    expect(client.lastTurn?.hash).toBe('123');
    // Orders were reset for the new turn: re-sending the same orders goes out again.
    client.syncOrders([{ type: 'SleepUnit', unit: 4 }]);
    expect(sockets[0].types().filter((t) => t === 'orders')).toHaveLength(2);
  });

  it('tracks seats and teammate status', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({
      type: 'seats',
      seats: [
        { seat: 0, player: 0, name: 'Ana', faction: 'India', connected: true, ready: true, orders: 3 },
        { seat: 1, player: 1, name: 'Ben', faction: 'Byzantium', connected: true, ready: false, orders: 0 },
      ],
    });
    expect(client.teammateStatus()?.name).toBe('Ana');
    expect(client.myStatus()?.ready).toBe(false);
  });

  it('reconnects with exponential backoff, re-joins the same seat and restores orders', () => {
    const { client, sockets, log } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(5) });
    const orders: Order[] = [{ type: 'SleepUnit', unit: 4 }, { type: 'SleepUnit', unit: 5 }];
    client.syncOrders(orders);

    sockets[0].drop();
    expect(client.state).toBe('reconnecting');
    expect(client.backoffMs(1)).toBe(500);
    expect(client.backoffMs(2)).toBe(1000);
    expect(client.backoffMs(10)).toBe(8000);
    vi.advanceTimersByTime(499);
    expect(sockets).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(sockets).toHaveLength(2);
    // Second attempt fails too: next wait is 1 s.
    sockets[1].drop();
    vi.advanceTimersByTime(999);
    expect(sockets).toHaveLength(2);
    vi.advanceTimersByTime(1);
    expect(sockets).toHaveLength(3);
    sockets[2].open();
    expect(sockets[2].sent[0]).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' });
    sockets[2].push({ type: 'welcome', seat: 1, game_id: 'g1', orders });
    expect(sockets[2].types()).toEqual(['join']);
    // The authoritative orders survive the view and are not replayed on reconnect.
    sockets[2].push({ type: 'view', view: view(5) });
    expect(client.pendingOrders()).toEqual(orders);
    client.syncOrders(orders);
    expect(sockets[2].types().filter((t) => t === 'orders')).toHaveLength(0);
    expect(log.filter((l) => l === 'conn open')).toHaveLength(2);
  });

  it.each([
    { gameId: 'g1', turn: 6, reason: 'the turn advanced' },
    { gameId: 'g2', turn: 5, reason: 'the game changed at the same turn' },
  ])('discards old orders when $reason while disconnected', ({ gameId, turn }) => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(5) });
    const orders = [{ type: 'RangedAttack' as const, unit: 4, target: { q: 2, r: 3 } }];
    client.syncOrders(orders);
    sockets[0].push({ type: 'validation', errors: [{ index: 0, message: 'old validation' }] });
    sockets[0].drop();
    vi.advanceTimersByTime(500);
    sockets[1].open();
    client.syncOrders(orders); // Editing or Ready during the handshake must not replay old orders.
    client.setReady(true);
    sockets[1].push({ type: 'welcome', seat: 1, game_id: gameId, orders: [] });
    client.syncOrders(orders);
    client.setReady(true);
    expect(sockets[1].types()).toEqual(['join']);

    sockets[1].push({ type: 'view', view: view(turn) });
    client.setReady(true);
    expect(sockets[1].sent.slice(1)).toEqual([
      { type: 'ready', game_id: gameId, turn, ready: true },
    ]);
    expect(client.validate(1, [])).toEqual([]);
  });

  it.each(['disconnected', 'before welcome', 'before view'] as const)(
    'synchronizes a cancellation made %s before Ready on a same-turn reconnect',
    (when) => {
      const { client, sockets } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[0].push({ type: 'view', view: view(5) });
      client.syncOrders([{ type: 'RangedAttack', unit: 4, target: { q: 2, r: 3 } }]);
      sockets[0].drop();
      if (when === 'disconnected') client.syncOrders([]);
      vi.advanceTimersByTime(500);
      sockets[1].open();
      if (when === 'before welcome') client.syncOrders([]);
      sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [{ type: 'RangedAttack', unit: 4, target: { q: 2, r: 3 } }] });
      if (when === 'before view') client.syncOrders([]);
      expect(sockets[1].types()).toEqual(['join']);
      sockets[1].push({ type: 'view', view: view(5) });
      expect(sockets[1].sent.at(-1)).toEqual({ type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders: [] });
      client.setReady(true);
      expect(sockets[1].sent.slice(1)).toEqual([
        { type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders: [] },
        { type: 'ready', game_id: 'g1', turn: 5, ready: true },
      ]);
    },
  );

  it('retries orders after a send throws instead of deduplicating an unsent list', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(5) });
    client.syncOrders([{ type: 'SleepUnit', unit: 4 }]);
    const send = vi.spyOn(sockets[0], 'send').mockImplementationOnce(() => {
      throw new Error('send failed');
    });
    expect(() => client.syncOrders([])).toThrow('send failed');
    client.syncOrders([]);
    expect(send).toHaveBeenCalledTimes(2);
    expect(sockets[0].sent.at(-1)).toEqual({ type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders: [] });
  });

  it('does not deduplicate orders changed while the socket cannot send', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(5) });
    client.syncOrders([{ type: 'SleepUnit', unit: 4 }]);
    sockets[0].readyState = 3;
    client.syncOrders([]);
    expect(sockets[0].sent.at(-1)).toEqual({ type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders: [{ type: 'SleepUnit', unit: 4 }] });
    sockets[0].readyState = 1;
    client.syncOrders([]);
    expect(sockets[0].sent.at(-1)).toEqual({ type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders: [] });
  });

  it('stops reconnecting on explicit leave but keeps the credential for manual rejoin', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    client.disconnect();
    vi.advanceTimersByTime(20000);
    expect(sockets).toHaveLength(1);
    expect(client.state).toBe('closed');
    expect(JSON.parse(sessionStorage.getItem('legatum.lan.seat')!)).toMatchObject({ token: 'seat-token', autoJoin: false });
    expect(new RemoteClient(1, 'Ben', 'ws://host/ws').token).toBe('seat-token');
  });

  it('waits for the join snapshot before Ready and sends an explicit cancellation of retained orders', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    client.setReady(true);
    expect(sockets[0].types()).toEqual(['join']);
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [{ type: 'DisbandUnit', unit: 4 }] });
    client.setReady(true);
    expect(sockets[0].types()).toEqual(['join']);
    sockets[0].push({ type: 'view', view: view(5) });
    client.syncOrders([]);
    client.setReady(true);
    expect(sockets[0].sent.slice(1)).toEqual([{ type: 'orders', game_id: 'g1', turn: 5, revision: expect.any(Number), orders: [] }, { type: 'ready', game_id: 'g1', turn: 5, ready: true }]);
  });

  it.each([1000, 1006])('stops after a takeover instead of stealing the seat back (close %i)', (code) => {
    // Two windows on the same seat, sharing one fake server that closes the older socket.
    const a = setup();
    const b = setup();
    a.client.connect();
    a.sockets[0].open();
    a.sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    a.sockets[0].push({ type: 'view', view: view(1) });
    b.client.connect();
    b.sockets[0].open();
    // Server: B's join takes the seat; A gets an error and its socket is closed.
    b.sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    b.sockets[0].push({ type: 'view', view: view(1) });
    a.sockets[0].push({ type: 'error', code: 'seat_taken', message: 'Another browser took over this seat.' });
    a.sockets[0].push({ type: 'pong' });
    a.sockets[0].drop(code);
    expect(a.client.state).toBe('taken');
    expect(a.log).toContain('conn taken');
    vi.advanceTimersByTime(60000);
    // A never reconnects on its own, so B keeps the seat.
    expect(a.sockets).toHaveLength(1);
    expect(b.client.state).toBe('open');
    // The player chooses to rejoin: A opens a new socket and joins again.
    a.client.rejoin();
    expect(a.sockets).toHaveLength(2);
    a.sockets[1].open();
    expect(a.sockets[1].sent[0]).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' });
    a.sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    a.sockets[1].drop();
    expect(a.client.state).toBe('reconnecting');
    vi.advanceTimersByTime(500);
    expect(a.sockets).toHaveLength(3);
  });

  it.each([
    { reconnect: false, welcomed: false },
    { reconnect: false, welcomed: true },
    { reconnect: true, welcomed: false },
    { reconnect: true, welcomed: true },
  ])('honors takeover before a complete view (reconnect=$reconnect, welcomed=$welcomed)', ({ reconnect, welcomed }) => {
    const { client, sockets } = setup();
    client.connect(); sockets[0].open();
    if (reconnect) {
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[0].push({ type: 'view', view: view(1) });
      sockets[0].drop(); vi.advanceTimersByTime(500); sockets[1].open();
    }
    const socket = sockets.at(-1)!;
    if (welcomed) socket.push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    expect(client.state).toBe(reconnect ? 'reconnecting' : 'connecting');
    socket.push({ type: 'error', code: 'seat_taken', message: 'Another window took this seat.' });
    socket.drop();
    expect(client.state).toBe('taken');
    const count = sockets.length;
    vi.advanceTimersByTime(60000);
    expect(sockets).toHaveLength(count);
    client.rejoin(); sockets.at(-1)!.open();
    expect(sockets.at(-1)!.sent).toEqual([{ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' }]);
    client.disconnect();
  });

  it.each([
    { message: 'bad order' },
    { code: 'bad_request', message: 'bad order' },
    { message: 'Another browser took over this seat.' },
  ])('reconnects after a non-takeover error and close 1006: %j', (error) => {
    const { client, sockets, log } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'error', ...error });
    sockets[0].drop(1006);
    expect(log).toContain(`error ${error.message}`);
    expect(log).not.toContain('conn taken');
    expect(client.state).toBe('reconnecting');
    vi.advanceTimersByTime(500);
    expect(sockets).toHaveLength(2);
    sockets[1].open();
    expect(sockets[1].sent[0]).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' });
    sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[1].push({ type: 'view', view: view(1) });
    expect(client.state).toBe('open');
  });

  it('an error on a joined socket that stays open is not a takeover', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: view(1) });
    sockets[0].push({ type: 'error', message: 'bad order' });
    sockets[0].push({ type: 'pong' });
    expect(client.state).toBe('open');
    // A later network drop is a normal disconnect: reconnect.
    sockets[0].drop();
    expect(client.state).toBe('reconnecting');
    vi.advanceTimersByTime(500);
    expect(sockets).toHaveLength(2);
  });

  it('surfaces server errors and ignores garbage frames', () => {
    const { client, sockets, log } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].onmessage?.({ data: 'not json' });
    sockets[0].push({ type: 'error', message: 'seat taken' });
    expect(log).toContain('error seat taken');
    expect(() => client.endTurn()).toThrow();
  });

  it('pings every 20 s while joined', () => {
    const { client, sockets } = setup();
    client.connect();
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
    vi.advanceTimersByTime(40000);
    expect(sockets[0].types().filter((t) => t === 'ping')).toHaveLength(2);
  });
});

describe('online game status', () => {
  const res = (ok: boolean, body: string) => async () => ({ ok, status: ok ? 200 : 404, text: async () => body });

  it('reads the game from /api/status', async () => {
    const status = { mode: 'server', has_game: false, turn: 0, seats: [], is_local: true };
    expect(await fetchStatus('https://r/rooms/a', res(true, JSON.stringify(status)))).toEqual(status);
  });

  it('is null on 404, HTML or network errors', async () => {
    expect(await fetchStatus('https://r/rooms/a', res(false, 'nope'))).toBeNull();
    expect(await fetchStatus('https://r/rooms/a', res(true, '<!doctype html><html>'))).toBeNull();
    expect(
      await fetchStatus('https://r/rooms/a', async () => {
        throw new Error('ECONNREFUSED');
      }),
    ).toBeNull();
  });

  it('hosts a game with POST /api/game', async () => {
    const calls: { url: string; method?: string; body?: string }[] = [];
    const status = { mode: 'server', has_game: true, turn: 1, seats: [], is_local: true };
    const out = await hostGame({ seed: '7', width: 48, height: 32, players: [], turn_limit: null }, '', async (url, init) => {
      calls.push({ url, method: init?.method, body: init?.body });
      return { ok: true, status: 200, text: async () => JSON.stringify(status) };
    });
    expect(calls[0].url).toBe('/api/game');
    expect(calls[0].method).toBe('POST');
    expect(JSON.parse(calls[0].body!).seed).toBe('7');
    expect(out.has_game).toBe(true);
    await expect(hostGame({ seed: '7', width: 48, height: 32, players: [], turn_limit: null }, '', res(false, 'loopback only'))).rejects.toThrow(
      'loopback only',
    );
  });

  describe('relay close codes', () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());
    const joined = () => {
      const t = setup();
      t.client.connect();
      t.sockets[0].open();
      t.sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      t.sockets[0].push({ type: 'view', view: view(1) });
      return t;
    };

    it('stops and says why on 1013 for too many connections from this address', () => {
      const { client, sockets, log } = joined();
      sockets[0].drop(1013, 'too many connections from one address');
      expect(log).toContain(`error ${MSG_TOO_MANY_WINDOWS}`);
      expect(client.state).toBe('closed');
      vi.advanceTimersByTime(60_000);
      expect(sockets).toHaveLength(1);
      // Rejoin, as the banner offers: a new socket takes the same seat back.
      client.rejoin();
      sockets[1].open();
      sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[1].push({ type: 'view', view: view(1) });
      expect(client.state).toBe('open');
    });

    it('keeps reconnecting on 1013 for a host that is away', () => {
      const { client, sockets } = joined();
      sockets[0].drop(1013, 'host not connected');
      expect(client.state).toBe('reconnecting');
      vi.advanceTimersByTime(500);
      expect(sockets).toHaveLength(2);
    });

    it('pauses 30 seconds after 4029, retries once, then stops', () => {
      const { client, sockets, log } = joined();
      sockets[0].drop(4029, 'too many messages');
      expect(log).toContain(`error ${MSG_TOO_FAST}`);
      vi.advanceTimersByTime(29_999);
      expect(sockets).toHaveLength(1);
      vi.advanceTimersByTime(1);
      expect(sockets).toHaveLength(2);
      sockets[1].open();
      sockets[1].drop(4029, 'too many messages');
      expect(log).toContain(`error ${MSG_STILL_TOO_FAST}`);
      expect(client.state).toBe('closed');
      vi.advanceTimersByTime(120_000);
      expect(sockets).toHaveLength(2);
    });

    it('allows a new pause after the game has been flowing again', () => {
      const { sockets } = joined();
      sockets[0].drop(4029, 'too many messages');
      vi.advanceTimersByTime(30_000);
      sockets[1].open();
      sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[1].push({ type: 'view', view: view(2) });
      sockets[1].drop(4029, 'too many messages');
      vi.advanceTimersByTime(30_000);
      expect(sockets).toHaveLength(3);
    });

    it('reconnects as usual on other codes', () => {
      const { sockets } = joined();
      sockets[0].drop(1006);
      vi.advanceTimersByTime(500);
      expect(sockets).toHaveLength(2);
    });

    it('asks again when only a city approach or departure changes', () => {
      const { client, sockets } = joined();
      const target = { q: 6, r: 6 };
      const ask = (path: typeof target[], departing: number[]) =>
        client.assault(0, 1, target, 'Melee', [], [], [], { routes: [{ unit: 1, path }], departing });
      ask([target], []);
      ask([target], []);
      ask([{ q: 6, r: 5 }, target], []);
      ask([{ q: 6, r: 5 }, target], [2]);
      const sent = sockets[0].sent.filter((m) => m.type === 'assault');
      expect(sent).toHaveLength(3);
      expect(sent[2]).toMatchObject({ movement: { departing: [2], routes: [{ unit: 1, path: [{ q: 6, r: 5 }, target] }] } });
    });

    it('keeps combinedForecast off when connected to an older host that omits combined_forecast in welcome', () => {
      const { client, sockets } = joined();
      const target = { q: 6, r: 6 };
      const attacks = [{ unit: 1, kind: 'Ranged' as const }, { unit: 2, kind: 'Ranged' as const }];
      expect(client.combinedForecast(0, target, attacks, 1)).toBeNull();
      expect(sockets[0].sent.filter((m) => m.type === 'combined_forecast')).toHaveLength(0);
    });

    it('asks the host which aircraft a raze destroys, and says "not known" until it answers', () => {
      const { client, sockets, log } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [], raze_aircraft: true });
      sockets[0].push({ type: 'view', view: view(1) });
      const asked = () => sockets[0].sent.filter((m) => m.type === 'raze_aircraft') as { req_id: number; city: number; orders: unknown }[];
      const rebase = [{ type: 'Rebase' as const, plane: 5, to: 3 }];
      expect(client.razeLostAircraft(1, 7, [])).toBeNull();
      expect(client.razeLostAircraft(1, 7, [])).toBeNull();
      expect(client.razeLostAircraft(1, 7, rebase)).toBeNull();
      expect(asked()).toMatchObject([{ city: 7, orders: [] }, { city: 7, orders: rebase }]);
      sockets[0].push({ type: 'raze_aircraft', req_id: asked()[1].req_id, lost: [] });
      expect(client.razeLostAircraft(1, 7, rebase)).toEqual([]);
      expect(client.razeLostAircraft(1, 7, [])).toBeNull();
      sockets[0].push({ type: 'raze_aircraft', req_id: asked()[0].req_id, lost: [5] });
      expect(client.razeLostAircraft(1, 7, [])).toEqual([5]);
      // An unknown (`null`) answer from the host is cached and does not re-request.
      const freeTech = [{ type: 'Action' as const, action: { action: 'ChooseFreeTechs' as const, techs: ['AutonomousSystems' as const] } }];
      expect(client.razeLostAircraft(1, 7, freeTech)).toBeNull();
      expect(asked()).toHaveLength(3);
      sockets[0].push({ type: 'raze_aircraft', req_id: asked()[2].req_id, lost: null });
      expect(client.razeLostAircraft(1, 7, freeTech)).toBeNull();
      expect(asked()).toHaveLength(3);
      // A new view drops every answer.
      sockets[0].push({ type: 'view', view: view(2) });
      expect(client.razeLostAircraft(1, 7, [])).toBeNull();
      expect(log).not.toContain('error');
    });

    it('never asks a host that does not answer raze_aircraft', () => {
      const { client, sockets } = joined();
      expect(client.razeLostAircraft(1, 7, [])).toBeNull();
      expect(sockets[0].sent.filter((m) => m.type === 'raze_aircraft')).toHaveLength(0);
    });

    it('keys combined_forecast replies to (turn, queue_revision) and ignores stale replies', () => {
      const { client, sockets } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [], combined_forecast: true });
      sockets[0].push({ type: 'view', view: view(1) });
      const target = { q: 6, r: 6 };
      const a1 = [{ unit: 1, kind: 'Ranged' as const }, { unit: 2, kind: 'Ranged' as const }];
      const a2 = [...a1, { unit: 3, kind: 'Melee' as const }];
      expect(client.combinedForecast(0, target, a1, 1)).toBeNull();
      const req1 = sockets[0].sent.find((m) => m.type === 'combined_forecast') as { req_id: number; turn: number; queue_revision: number };
      expect(req1).toMatchObject({ turn: 1, queue_revision: 1 });

      // Queue advances to revision 2 before req1 replies: req1's late reply must be ignored.
      expect(client.combinedForecast(0, target, a2, 2)).toBeNull();
      const req2 = sockets[0].sent.filter((m) => m.type === 'combined_forecast')[1] as { req_id: number; turn: number; queue_revision: number };
      expect(req2).toMatchObject({ turn: 1, queue_revision: 2 });

      const stale = {
        defender: 10, defender_owner: 1, defender_kind: 'Spearman' as const, defender_hp: 50,
        hp_after_ranged: 20, hp_after: 20, ranged_damage: 30, city_fire_damage: 0, melee_damage: 0,
        killed_in_ranged: false, killed: false, total_reply: 0, attacks: [],
      };
      sockets[0].push({ type: 'combined_forecast', req_id: req1.req_id, turn: 1, queue_revision: 1, forecast: stale });
      expect(client.combinedForecast(0, target, a2, 2)).toBeNull();

      const fresh = { ...stale, hp_after: 0, melee_damage: 25, killed: true };
      sockets[0].push({ type: 'combined_forecast', req_id: req2.req_id, turn: 1, queue_revision: 2, forecast: fresh });
      expect(client.combinedForecast(0, target, a2, 2)).toEqual(fresh);
    });

    it('tracks explicit protocol phases across handshake, turn wait, rate-limit, takeover, and disconnect', () => {
      const { client, sockets } = setup();
      client.token = null;
      expect(client.phase).toBe('closed');
      client.connect();
      expect(client.phase).toBe('claiming');
      sockets[0].open();
      sockets[0].push({ type: 'seat_token', seat: 1, game_id: 'g1', token: 'tok' });
      expect(client.phase).toBe('joining');
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      expect(client.phase).toBe('awaiting-view');
      sockets[0].push({ type: 'view', view: view(1) });
      expect(client.phase).toBe('open');
      sockets[0].push({ type: 'turn', turn: 2, events: [], hash: 'h', finished: false, winner: null });
      expect(client.phase).toBe('turn-pending-view');
      sockets[0].push({ type: 'view', view: view(2) });
      expect(client.phase).toBe('open');
      sockets[0].drop(4029, 'too many messages');
      expect(client.phase).toBe('rate-limited');
      vi.advanceTimersByTime(30_000);
      expect(client.phase).toBe('joining');
      sockets[1].open();
      sockets[1].push({ type: 'error', code: 'seat_taken', message: 'taken' });
      sockets[1].drop();
      expect(client.phase).toBe('taken');
      client.disconnect();
      expect(client.phase).toBe('closed');
    });

    it('stops pingTimer and clears reconnectTimer on restart() and disconnect()', () => {
      const { client, sockets } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[0].push({ type: 'view', view: view(1) });
      // rejoin() while open must stop the previous socket's pingTimer immediately.
      client.rejoin();
      sockets[1].open();
      vi.advanceTimersByTime(60_000);
      expect(sockets[0].types().filter((t) => t === 'ping')).toHaveLength(0);
      expect(sockets[1].types().filter((t) => t === 'ping')).toHaveLength(0);

      // rejoin() while reconnecting must clear the pending reconnect timer so no duplicate socket opens.
      sockets[1].drop();
      expect(client.phase).toBe('reconnecting');
      client.rejoin();
      expect(sockets).toHaveLength(3);
      vi.advanceTimersByTime(10_000);
      expect(sockets).toHaveLength(3);

      // disconnect() while open stops pingTimer and creates no further sockets.
      sockets[2].open();
      sockets[2].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[2].push({ type: 'view', view: view(1) });
      client.disconnect();
      vi.advanceTimersByTime(60_000);
      expect(sockets[2].types().filter((t) => t === 'ping')).toHaveLength(0);
      expect(sockets).toHaveLength(3);
    });

    it('resets combinedQueueRev when a new turn or game view arrives', () => {
      const { client, sockets } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [], combined_forecast: true });
      sockets[0].push({ type: 'view', view: view(1) });
      const target = { q: 6, r: 6 };
      const attacks = [{ unit: 1, kind: 'Ranged' as const }, { unit: 2, kind: 'Ranged' as const }];
      expect(client.combinedForecast(0, target, attacks, 5)).toBeNull();
      expect(sockets[0].sent.at(-1)).toMatchObject({ type: 'combined_forecast', turn: 1, queue_revision: 5 });

      // Turn advances: queueRevision resets back to 1 in the store and must not be rejected as < 5.
      sockets[0].push({ type: 'view', view: view(2) });
      expect(client.combinedForecast(0, target, attacks, 1)).toBeNull();
      const req = sockets[0].sent.at(-1) as { req_id: number; turn: number; queue_revision: number };
      expect(req).toMatchObject({ type: 'combined_forecast', turn: 2, queue_revision: 1 });
      const reply = {
        defender: 10, defender_owner: 1, defender_kind: 'Spearman' as const, defender_hp: 50,
        hp_after_ranged: 20, hp_after: 20, ranged_damage: 30, city_fire_damage: 0, melee_damage: 0,
        killed_in_ranged: false, killed: false, total_reply: 0, attacks: [],
      };
      sockets[0].push({ type: 'combined_forecast', req_id: req.req_id, turn: 2, queue_revision: 1, forecast: reply });
      expect(client.combinedForecast(0, target, attacks, 1)).toEqual(reply);
    });

    it('closes cleanly instead of leaving a zombie socket when joining without a token', () => {
      const { client, sockets, log } = setup();
      client.token = null;
      client.connect();
      sockets[0].open();
      expect(sockets[0].types()).toEqual(['game_take']);
      sockets[0].drop();
      vi.advanceTimersByTime(500);
      sockets[1].open();
      expect(sockets[1].sent).toEqual([]);
      expect(sockets[1].readyState).toBe(3);
      expect(client.state).toBe('closed');
      expect(client.phase).toBe('closed');
      expect(log).toContain('error The seat claim was interrupted. Join again to retry.');
      vi.advanceTimersByTime(60_000);
      expect(sockets).toHaveLength(2);
    });

    it('breaks out of turn-pending-view deadlock via reconnect if the follow-up view never arrives', () => {
      const { client, sockets } = setup();
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[0].push({ type: 'view', view: view(4) });
      sockets[0].push({ type: 'turn', turn: 5, events: [], hash: 'h', finished: false, winner: null });
      expect(client.phase).toBe('turn-pending-view');
      expect(client.setReady(true)).toBe(false);

      // No view arrives before the watchdog fires: close stalled socket and resync.
      vi.advanceTimersByTime(TURN_VIEW_TIMEOUT_MS);
      expect(sockets[0].readyState).toBe(3);
      expect(client.phase).toBe('reconnecting');
      expect(client.state).toBe('reconnecting');

      vi.advanceTimersByTime(500);
      expect(sockets).toHaveLength(2);
      sockets[1].open();
      sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[1].push({ type: 'view', view: view(5) });
      expect(client.phase).toBe('open');
      expect(client.setReady(true)).toBe(true);
    });

    it('cancels the turn-view watchdog on explicit seat_taken so a delayed first close cannot steal the seat back', () => {
      class DeferredCloseSocket extends FakeSocket {
        closeCalls = 0;
        override close() {
          this.closeCalls++;
          this.readyState = 3;
          // Defer onclose until explicitly delivered so the first close event arrives past the watchdog timeout.
        }
      }
      const sockets: DeferredCloseSocket[] = [];
      const client = new RemoteClient(1, 'Ben', 'ws://host/ws', (url) => {
        const s = new DeferredCloseSocket(url);
        sockets.push(s);
        return s;
      });
      client.token = 'seat-token';
      client.connect();
      sockets[0].open();
      sockets[0].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[0].push({ type: 'view', view: view(4) });
      sockets[0].push({ type: 'turn', turn: 5, events: [], hash: 'h', finished: false, winner: null });
      expect(client.phase).toBe('turn-pending-view');

      // Another window takes the seat while the view is still missing, before the watchdog fires.
      sockets[0].push({ type: 'error', code: 'seat_taken', message: 'Another window took this seat.' });
      expect(sockets[0].closeCalls).toBe(1);
      expect(client.phase).toBe('taken');
      expect(client.state).toBe('taken');

      // Advance past the turn-view timeout and past normal reconnect delays BEFORE the first onclose arrives.
      vi.advanceTimersByTime(TURN_VIEW_TIMEOUT_MS + 60_000);
      expect(sockets).toHaveLength(1);
      expect(client.phase).toBe('taken');
      expect(client.state).toBe('taken');

      // Now deliver the delayed first close event from the old socket: ignored and schedules no reconnect.
      sockets[0].drop(1000);
      vi.advanceTimersByTime(60_000);
      expect(sockets).toHaveLength(1);
      expect(client.phase).toBe('taken');
      expect(client.state).toBe('taken');

      // Manual rejoin opens a new socket cleanly.
      client.rejoin();
      expect(sockets).toHaveLength(2);
      sockets[1].open();
      expect(sockets[1].sent[0]).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' });
    });

    it('preserves a reconnecting socket when a 1013 too-many-connections error listener calls rejoin()', () => {
      const { client, sockets } = joined();
      client.on({
        error: (_msg, code) => {
          if (code === 'too_many_connections') client.rejoin();
        },
      });
      sockets[0].drop(1013, 'too many connections');
      expect(sockets).toHaveLength(2);
      expect(client.phase).toBe('joining');
      expect(client.state).toBe('connecting');

      sockets[1].open();
      expect(sockets[1].sent[0]).toEqual({ type: 'join', seat: 1, name: 'Ben', token: 'seat-token' });
      sockets[1].push({ type: 'welcome', seat: 1, game_id: 'g1', orders: [] });
      sockets[1].push({ type: 'view', view: view(4) });
      expect(client.phase).toBe('open');
      expect(client.state).toBe('open');
    });

    it('does not schedule a 30s retry when a 4029 error listener calls disconnect()', () => {
      const { client, sockets } = joined();
      client.on({
        error: (_msg, code) => {
          if (code === 'too_fast') client.disconnect();
        },
      });
      sockets[0].drop(4029, 'too many messages');
      expect(client.phase).toBe('closed');
      expect(client.state).toBe('closed');
      vi.advanceTimersByTime(120_000);
      expect(sockets).toHaveLength(1);
      expect(client.phase).toBe('closed');
    });

    it('does not open a socket when a connecting callback synchronously calls disconnect()', () => {
      const { client, sockets } = setup();
      client.on({
        connection: (state) => {
          if (state === 'connecting') client.disconnect();
        },
      });
      client.connect();
      expect(client.phase).toBe('closed');
      expect(client.state).toBe('closed');
      expect(sockets).toHaveLength(0);
      vi.advanceTimersByTime(60_000);
      expect(sockets).toHaveLength(0);
    });
  });
});
