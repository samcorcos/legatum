import { beforeEach, expect, it, vi } from 'vitest';
import { BrowserHost, MAX_BACKOFF_MS, MIN_BACKOFF_MS, PING_MS, RelayRefusal, refusalMessage, retryLine, retryWouldFail, wsBase, type HostEngine, type TunnelSocket } from './browserHost';
import { KIND_BYE, KIND_CLOSE, KIND_DATA, KIND_OPEN, KIND_PING, KIND_STATUS, KIND_SUMMARY, decodeFrame, encodeFrame, frameText } from './tunnel';

/** An engine that echoes: every received text goes back to its sender. */
class FakeEngine implements HostEngine {
  next = 1;
  out = new Map<number, { texts: string[]; close: boolean }>();
  disconnected: number[] = [];
  statusText = '{"mode":"server","seats":[]}';
  save: string | undefined;
  recordings: string[] = [];
  freed = false;
  connect() { return this.next++; }
  receive(conn: number, text: string) {
    const o = this.out.get(conn) ?? { texts: [], close: false };
    o.texts.push(text === 'quit' ? 'bye' : text);
    if (text === 'quit') o.close = true;
    this.out.set(conn, o);
  }
  disconnect(conn: number) { this.disconnected.push(conn); }
  tick() {}
  drain() {
    const out = [...this.out.entries()].map(([conn, o]) => ({ conn, ...o }));
    this.out.clear();
    return JSON.stringify(out);
  }
  status(isLocal: boolean) { return isLocal ? this.statusText.replace('}', ',"is_local":true}') : this.statusText; }
  summary() { return '{"players":1}'; }
  new_game() { this.save = 'saved'; }
  load_game() {}
  open_guest_seats() {}
  joinCode: string | null | undefined;
  set_join_code(code?: string | null) { this.joinCode = code; }
  save_game() { if (!this.live) throw new Error('No game in progress'); return 'live save'; }
  live = true;
  configure_staging() {}
  close_staging() {}
  start_staging() { return '{"code":"not_ready","message":"Not everyone is ready."}'; }
  take_save() { const s = this.save; this.save = undefined; return s; }
  take_recordings() { const r = JSON.stringify(this.recordings); this.recordings = []; return r; }
  take_public_recordings() { const r = JSON.stringify(this.recordings.map((x) => `public ${x}`)); this.recordings = []; return r; }
  free() { this.freed = true; }
}

class FakeTunnel implements TunnelSocket {
  binaryType = '';
  readyState = 0;
  sent: Uint8Array[] = [];
  closed = false;
  onopen: TunnelSocket['onopen'] = null;
  onmessage: TunnelSocket['onmessage'] = null;
  onclose: TunnelSocket['onclose'] = null;
  onerror: TunnelSocket['onerror'] = null;
  constructor(readonly url: string) {}
  send(data: Uint8Array) { this.sent.push(data); }
  close() { this.closed = true; this.readyState = 3; }
  open() { this.readyState = 1; this.onopen?.({}); }
  drop() { this.readyState = 3; this.onclose?.({}); }
  frame(conn: number, kind: number, text = '') { this.onmessage?.({ data: encodeFrame(conn, kind, text).buffer }); }
  frames() { return this.sent.map((s) => decodeFrame(s)!); }
}

let engine: FakeEngine;
let tunnels: FakeTunnel[];
let calls: { url: string; method?: string; body?: string }[];
let statusCode: number;
let timers: { f: () => void; ms: number; every: boolean; dead: boolean }[];

const options = (over: Partial<ConstructorParameters<typeof BrowserHost>[0]> = {}) => ({
  relay: 'https://relay.test/',
  announce: { name: 'Ada', build: 'b', rules_version: 1, protocol: 1 },
  engine,
  socket: (url: string) => { const t = new FakeTunnel(url); tunnels.push(t); return t; },
  fetch: async (url: string, init?: { method?: string; body?: string }) => {
    calls.push({ url, method: init?.method, body: init?.body });
    const body = url.endsWith('/rooms') ? { room: `room${calls.length}`, host_key: 'k' } : {};
    const status = url.endsWith('/rooms') ? 200 : statusCode;
    return { ok: status < 300, status, json: async () => body, text: async () => JSON.stringify(body) };
  },
  now: () => 0,
  timers: {
    set: (f: () => void, ms: number) => { const t = { f, ms, every: false, dead: false }; timers.push(t); return t; },
    clear: (t: unknown) => { (t as { dead: boolean }).dead = true; },
    every: (f: () => void, ms: number) => { const t = { f, ms, every: true, dead: false }; timers.push(t); return t; },
    stop: (t: unknown) => { (t as { dead: boolean }).dead = true; },
  },
  ...over,
});
const live = (ms: number, every = false) => timers.filter((t) => t.ms === ms && t.every === every && !t.dead);
const fireReconnect = async () => {
  const t = timers.filter((x) => !x.every && !x.dead).at(-1)!;
  t.dead = true;
  t.f();
  await vi.waitFor(() => expect(tunnels.at(-1)!.closed || tunnels.at(-1)!.readyState === 0).toBe(true));
};

beforeEach(() => {
  engine = new FakeEngine();
  tunnels = [];
  calls = [];
  statusCode = 200;
  timers = [];
});

it('announces the room, opens the tunnel and pushes the status and lobby row', async () => {
  const host = new BrowserHost(options());
  const key = await host.start();
  expect(calls[0]).toMatchObject({ url: 'https://relay.test/rooms', method: 'POST' });
  expect(key).toEqual({ room: 'room1', host_key: 'k' });
  expect(tunnels[0].url).toBe('wss://relay.test/rooms/room1/host?key=k');
  expect(tunnels[0].binaryType).toBe('arraybuffer');
  tunnels[0].open();
  expect(tunnels[0].frames().map((f) => [f.conn, f.kind])).toEqual([[0, KIND_STATUS], [0, KIND_SUMMARY]]);
  expect(frameText(tunnels[0].frames()[0])).toBe(engine.statusText);
});

it('tells the relay only that the game is locked, never the code, and leaves the code in the engine', async () => {
  engine.set_join_code('WOLF42');
  const host = new BrowserHost(options({ announce: { name: 'Ada', build: 'b', rules_version: 1, protocol: 1, locked: true } }));
  await host.start();
  tunnels[0].open();
  const body = JSON.parse(calls[0].body!) as Record<string, unknown>;
  expect(body.locked).toBe(true);
  expect(calls.map((c) => c.body ?? '').join('')).not.toContain('WOLF42');
  const sent = tunnels[0].frames().map((f) => frameText(f)).join('');
  expect(sent).not.toContain('WOLF42');
  expect(engine.joinCode).toBe('WOLF42');
});

it('routes guest frames to the engine and its replies back, chunking long ones', async () => {
  const host = new BrowserHost(options());
  await host.start();
  const t = tunnels[0];
  t.open();
  t.sent = [];
  t.frame(9, KIND_OPEN);
  t.frame(9, KIND_DATA, 'hello');
  expect(t.frames().map((f) => [f.conn, f.kind, frameText(f)])).toEqual([[9, KIND_DATA, 'hello']]);
  t.sent = [];
  const big = 'x'.repeat(300 * 1024);
  t.frame(9, KIND_DATA, big.slice(0, 10)); // a guest's message is short; the reply below is what is long
  engine.out.set(1, { texts: [big], close: false });
  host.pump();
  const chunks = t.frames().slice(1).map((f) => JSON.parse(frameText(f)) as { type: string; data: string });
  expect(chunks.length).toBe(2);
  expect(chunks.every((c) => c.type === 'chunk')).toBe(true);
  expect(chunks.map((c) => c.data).join('')).toBe(big);
  t.sent = [];
  t.frame(9, KIND_DATA, 'quit');
  expect(t.frames().map((f) => [f.conn, f.kind])).toEqual([[9, KIND_DATA], [9, KIND_CLOSE]]);
  t.frame(9, KIND_DATA, 'ignored');
  t.frame(10, KIND_OPEN);
  t.frame(10, KIND_CLOSE);
  expect(engine.disconnected).toEqual([2]);
});

it('closes a guest that sends an oversized message', async () => {
  const host = new BrowserHost(options());
  await host.start();
  tunnels[0].open();
  tunnels[0].frame(3, KIND_OPEN);
  tunnels[0].sent = [];
  tunnels[0].frame(3, KIND_DATA, 'y'.repeat(70 * 1024));
  expect(tunnels[0].frames().map((f) => [f.conn, f.kind])).toEqual([[3, KIND_CLOSE]]);
  expect(engine.disconnected).toEqual([1]);
});

it('pings every 20 s, and reconnects to the same room with doubling backoff, dropping guests', async () => {
  const states: string[] = [];
  const host = new BrowserHost(options({ onTunnel: (s) => states.push(s) }));
  await host.start();
  tunnels[0].open();
  tunnels[0].frame(4, KIND_OPEN);
  tunnels[0].sent = [];
  live(PING_MS, true)[0].f();
  expect(tunnels[0].frames().map((f) => f.kind)).toEqual([KIND_PING]);
  tunnels[0].drop();
  expect(engine.disconnected).toEqual([1]);
  expect(live(PING_MS, true)).toHaveLength(0);
  expect(timers.filter((t) => !t.every && !t.dead).map((t) => t.ms)).toEqual([MIN_BACKOFF_MS]);
  await fireReconnect();
  expect(tunnels[1].url).toBe(tunnels[0].url);
  tunnels[1].drop(); // never opened: ask the relay whether the room is still there (200: it is)
  expect(timers.filter((t) => !t.every && !t.dead).map((t) => t.ms)).toEqual([2 * MIN_BACKOFF_MS]);
  await fireReconnect();
  expect(calls.filter((c) => c.url.endsWith('/api/status'))).toHaveLength(1);
  expect(tunnels[2].url).toBe(tunnels[0].url);
  for (let i = 0; i < 8; i++) tunnels.at(-1)!.drop(), await fireReconnect();
  expect(Math.max(...timers.filter((t) => !t.every).map((t) => t.ms))).toBe(MAX_BACKOFF_MS);
  tunnels.at(-1)!.open();
  expect(states).toContain('reconnecting');
  expect(states.at(-1)).toBe('open');
  host.stop();
});

it('opens a new room when the relay has forgotten the old one', async () => {
  let room = '';
  const host = new BrowserHost(options({ room: { room: 'old', host_key: 'k0' }, onTunnel: (_s, k) => { room = k.room; } }));
  await host.start();
  expect(calls).toHaveLength(0);
  statusCode = 404;
  tunnels[0].drop();
  await fireReconnect();
  await vi.waitFor(() => expect(tunnels).toHaveLength(2));
  expect(calls.map((c) => c.url)).toEqual(['https://relay.test/rooms/old/api/status', 'https://relay.test/rooms']);
  expect(tunnels[1].url).toMatch(/\/rooms\/room2\/host\?key=k$/);
  expect(host.room?.room).toBe('room2');
  expect(room).toBe('room2');
});

it('says bye on stop, closes the tunnel and the in-tab sockets, and frees the engine', async () => {
  const host = new BrowserHost(options());
  await host.start();
  tunnels[0].open();
  const sock = host.socket();
  const closed = vi.fn();
  sock.onclose = closed;
  await Promise.resolve();
  tunnels[0].sent = [];
  host.stop();
  expect(tunnels[0].frames().map((f) => f.kind)).toEqual([KIND_BYE]);
  expect(tunnels[0].closed).toBe(true);
  await Promise.resolve();
  expect(closed).toHaveBeenCalled();
  expect(engine.freed).toBe(true);
  expect(timers.every((t) => t.dead)).toBe(true);
});

it("the host's own socket and admin calls reach the engine in the tab", async () => {
  const saves: string[] = [];
  const recordings: string[] = [];
  const host = new BrowserHost(options({ onSave: (s) => saves.push(s), onRecording: (r) => recordings.push(r) }));
  await host.start();
  const sock = host.socket();
  const got: string[] = [];
  sock.onmessage = (ev) => got.push(ev.data as string);
  const opened = new Promise((r) => { sock.onopen = r; });
  await opened;
  sock.send('hi');
  await Promise.resolve();
  expect(got).toEqual(['hi']);

  const status = await host.fetch('/api/status');
  expect(JSON.parse(await status.text())).toMatchObject({ is_local: true });
  engine.recordings = ['{"history":1}'];
  expect((await host.fetch('/api/game', { method: 'POST', body: '{}' })).ok).toBe(true);
  expect(saves).toEqual(['saved']);
  expect(recordings).toEqual(['{"history":1}']);
  const refused = await host.fetch('https://relay.test/rooms/x/api/staging/start', { method: 'POST' });
  expect(refused.status).toBe(409);
  expect(JSON.parse(await refused.text())).toMatchObject({ code: 'not_ready', message: 'Not everyone is ready.' });
  expect((await host.fetch('/api/nope')).status).toBe(404);

  const closed = new Promise((r) => { sock.onclose = r; });
  sock.close();
  await closed;
  expect(engine.disconnected).toEqual([1]);
});

/** A relay that answers POST /rooms with a refusal. */
const refusing = (status: number, error: string, retryAfter?: string, readable = true) => ({
  fetch: async () => ({
    ok: false,
    status,
    // A browser on another origin gets no Retry-After unless the relay exposes it: `readable` false hides it, as there.
    headers: { get: (n: string) => (readable && n.toLowerCase() === 'retry-after' ? retryAfter ?? null : null) },
    json: async () => ({ error }),
    text: async () => JSON.stringify({ error }),
  }),
});

const refusalOf = async (over: Parameters<typeof options>[0]) => {
  const host = new BrowserHost(options(over));
  const e = await host.start().then(() => null, (x: unknown) => x);
  expect(e).toBeInstanceOf(RelayRefusal);
  expect(tunnels).toHaveLength(0);
  return e as RelayRefusal;
};

it.each([
  [429, 'You are opening games too quickly.', '300', 'too_fast', 'You have opened too many games lately. Try again in 5 minutes.'],
  [429, 'You are opening games too quickly.', '1', 'too_fast', 'You have opened too many games lately. Try again in 1 minute.'],
  [429, 'You are opening games too quickly.', '601', 'too_fast', 'You have opened too many games lately. Try again in 11 minutes.'],
  [429, 'You already have 2 games open. Close one before hosting another.', undefined, 'too_many', 'Your internet connection already has 2 games open. Close one before hosting another.'],
  [429, 'Too many games are open from your network. Try again later.', undefined, 'network', 'Too many games are open from your network. Try again later.'],
  [503, 'This lobby is full. Try again in a few minutes.', undefined, 'full', 'The game list is full right now. Try again in a few minutes.'],
  [503, 'Hosting new games is paused. Try again later.', undefined, 'closed', 'Hosting new games is paused. Try again later.'],
  [400, 'invalid room announcement', undefined, 'other', 'Could not open your game. Try again.'],
] as const)('maps a %i from the relay (%s, Retry-After %s) to %s', async (status, error, retryAfter, kind, message) => {
  const e = await refusalOf(refusing(status, error, retryAfter));
  expect(e.kind).toBe(kind);
  expect(e.message).toBe(message);
});

it.each([
  ['You are opening games too quickly. Try again in a few minutes.', 'too_fast', 'You have opened too many games lately. Try again in a few minutes.'],
  ['You already have 2 games open. Close one before hosting another.', 'too_many', 'Your internet connection already has 2 games open. Close one before hosting another.'],
] as const)('tells the two 429s apart by their text when Retry-After cannot be read (%s)', async (error, kind, message) => {
  const e = await refusalOf(refusing(429, error, '300', false));
  expect(e.kind).toBe(kind);
  expect(e.message).toBe(message);
  expect(e.retryAfterS).toBeNull();
});

it('says a retry is useless only for the refusals that a retry cannot fix', () => {
  expect(retryLine('offline')).toBe('Try again');
  expect(retryLine('full')).toBe('Try again');
  expect(retryLine('other')).toBe('Try again');
  expect(retryLine('too_fast', 130)).toBe('Try again in 3 minutes');
  expect(retryLine('too_fast', null)).toBe('Try again in a few minutes');
  expect(retryLine('too_many')).toBe('Close one of your games first');
  expect(retryLine('closed')).toBe('Paused for now');
  expect(['too_fast', 'too_many', 'network', 'closed', 'offline', 'full', 'other'].filter((k) => retryWouldFail(k as never))).toEqual(['too_fast', 'too_many', 'network', 'closed']);
});

it('treats a network failure as offline with the connection advice', async () => {
  const e = await refusalOf({ fetch: async () => { throw new TypeError('Failed to fetch'); } });
  expect(e.kind).toBe('offline');
  expect(e.message).toBe(refusalMessage('offline'));
  expect(e.message).toMatch(/internet connection/);
});

it('never shows the relay or its status code in a refusal message', () => {
  for (const kind of ['too_fast', 'too_many', 'network', 'full', 'closed', 'offline', 'other'] as const) {
    expect(refusalMessage(kind, 120)).not.toMatch(/relay|socket|429|503|rate limit/i);
  }
});

it('never sends the host name to the public game list', async () => {
  let body = '';
  const host = new BrowserHost(options({
    announce: { name: '  Ada \u{1F600} of   Rome  ', build: 'b', rules_version: 1, protocol: 1 },
    fetch: async (_url, init) => {
      body = (init as { body?: string }).body ?? '';
      return { ok: true, status: 200, json: async () => ({ room: 'r', host_key: 'k' }), text: async () => '' };
    },
  }));
  await host.start();
  expect(JSON.parse(body).name).toBe('');
  expect(body).not.toContain('Ada');
  host.stop();
});

it('tells the host when the relay refuses to list a forgotten room again, and keeps trying', async () => {
  const seen: RelayRefusal[] = [];
  let announceCalls = 0;
  const host = new BrowserHost(options({
    room: { room: 'old', host_key: 'k0' },
    onRefused: (r) => seen.push(r),
    fetch: async (_url: string, init?: { method?: string }) => {
      if (init?.method === 'POST') {
        announceCalls++;
        return { ok: false, status: 429, headers: { get: () => '120' }, json: async () => ({ error: 'x' }), text: async () => '' };
      }
      return { ok: false, status: 404, json: async () => ({}), text: async () => '' };
    },
  }));
  await host.start();
  tunnels[0].drop();
  const t = timers.filter((x) => !x.every && !x.dead).at(-1)!;
  t.dead = true;
  t.f();
  await vi.waitFor(() => expect(seen).toHaveLength(1));
  expect(announceCalls).toBe(1);
  expect(seen[0].message).toBe('You have opened too many games lately. Try again in 2 minutes.');
  await vi.waitFor(() => expect(timers.some((t) => !t.every && !t.dead)).toBe(true));
  host.stop();
});

it('saveGame hands over the live save on demand, or null when there is no game', () => {
  const host = new BrowserHost(options());
  expect(host.saveGame()).toBe('live save');
  engine.live = false;
  expect(host.saveGame()).toBeNull();
});

it('a build that uploads games takes each history without typed names', async () => {
  const recordings: string[] = [];
  const host = new BrowserHost(options({ publicRecordings: true, onRecording: (r) => recordings.push(r) }));
  await host.start();
  engine.recordings = ['{"history":1}'];
  expect((await host.fetch('/api/game', { method: 'POST', body: '{}' })).ok).toBe(true);
  expect(recordings).toEqual(['public {"history":1}']);
  host.stop();
});

it('tracks explicit TunnelPhase transitions instead of inferring from backoff', async () => {
  const states: string[] = [];
  const host = new BrowserHost(options({ onTunnel: (s) => states.push(s) }));
  expect(host.tunnelPhase).toBe('idle');
  await host.start();
  expect(host.tunnelPhase).toBe('connecting');
  expect(states).toEqual(['connecting']);
  tunnels[0].open();
  expect(host.tunnelPhase).toBe('open');
  // First drop after being open resets backoff to MIN_BACKOFF_MS, yet the next attempt must still report 'reconnecting'.
  tunnels[0].drop();
  expect(host.tunnelPhase).toBe('reconnecting');
  await fireReconnect();
  expect(host.tunnelPhase).toBe('connecting');
  expect(states.at(-1)).toBe('reconnecting');
  tunnels[1].open();
  expect(host.tunnelPhase).toBe('open');
  host.stop();
  expect(host.tunnelPhase).toBe('closed');
});

it('does not leak tickTimer or open a tunnel when stop() races start() announce()', async () => {
  let resolveAnnounce!: (res: { ok: boolean; status: number; json(): Promise<unknown>; text(): Promise<string> }) => void;
  const host = new BrowserHost(options({
    fetch: () => new Promise((r) => { resolveAnnounce = r; }),
  }));
  const started = host.start();
  expect(host.tunnelPhase).toBe('announcing');
  host.stop();
  expect(host.tunnelPhase).toBe('closed');
  resolveAnnounce({ ok: true, status: 200, json: async () => ({ room: 'room1', host_key: 'k' }), text: async () => '' });
  await started;
  expect(tunnels).toHaveLength(0);
  expect(timers.every((t) => t.dead)).toBe(true);
  expect(host.tunnelPhase).toBe('closed');
});

it('LoopbackSocket stops microtask message delivery after close() and emits onclose once', async () => {
  const host = new BrowserHost(options());
  await host.start();
  const sock = host.socket();
  const received: string[] = [];
  const closed = vi.fn();
  sock.onmessage = (ev) => received.push(String(ev.data));
  sock.onclose = closed;
  await Promise.resolve();

  // Queue delivery, then close before the microtask drains.
  sock.send('msg1');
  sock.close();
  await Promise.resolve();
  expect(received).toEqual([]);
  expect(closed).toHaveBeenCalledTimes(1);

  // Stopping the host afterwards must not fire onclose a second time.
  host.stop();
  await Promise.resolve();
  expect(closed).toHaveBeenCalledTimes(1);
});

it('LoopbackSocket stops delivering remaining messages if onmessage calls close()', async () => {
  const host = new BrowserHost(options());
  await host.start();
  const sock = host.socket();
  const received: string[] = [];
  const closed = vi.fn();
  sock.onmessage = (ev) => {
    received.push(String(ev.data));
    sock.close();
  };
  sock.onclose = closed;
  await Promise.resolve();

  engine.out.set(1, { texts: ['first', 'second'], close: false });
  host.pump();
  await Promise.resolve();
  await Promise.resolve();
  expect(received).toEqual(['first']);
  expect(closed).toHaveBeenCalledTimes(1);
  host.stop();
});

it('does not open a tunnel or leave timers alive when onTunnel("connecting") calls stop()', async () => {
  let host!: BrowserHost;
  host = new BrowserHost(options({
    onTunnel: (state) => {
      if (state === 'connecting') host.stop();
    },
  }));
  await host.start();
  expect(host.tunnelPhase).toBe('closed');
  expect(engine.freed).toBe(true);
  expect(tunnels).toHaveLength(0);
  expect(timers.every((t) => t.dead)).toBe(true);
});

it('does not open a replacement tunnel or ping when onTunnel("reconnecting") or onTunnel("open") calls stop()', async () => {
  // Stop from onTunnel('open'): pingTimer and tickTimer must be stopped and no reconnect scheduled.
  let host1!: BrowserHost;
  host1 = new BrowserHost(options({
    onTunnel: (state) => {
      if (state === 'open') host1.stop();
    },
  }));
  await host1.start();
  tunnels[0].open();
  expect(host1.tunnelPhase).toBe('closed');
  expect(engine.freed).toBe(true);
  expect(timers.every((t) => t.dead)).toBe(true);
  expect(tunnels).toHaveLength(1);
  // Even if the stopped socket's onclose fires later, no reconnect timer is scheduled.
  tunnels[0].drop();
  expect(timers.every((t) => t.dead)).toBe(true);

  // Stop from onTunnel('reconnecting'): reconnect timer must be cleared and no new tunnel opened.
  engine = new FakeEngine();
  tunnels = [];
  timers = [];
  let host2!: BrowserHost;
  host2 = new BrowserHost(options({
    onTunnel: (state) => {
      if (state === 'reconnecting') host2.stop();
    },
  }));
  await host2.start();
  tunnels[0].open();
  tunnels[0].drop();
  expect(host2.tunnelPhase).toBe('closed');
  expect(engine.freed).toBe(true);
  expect(timers.every((t) => t.dead)).toBe(true);
  expect(tunnels).toHaveLength(1);
});

it('preplans one AI seat per host tick when engine.plan_ahead is exposed', async () => {
  let remaining = 2;
  const plan_ahead = vi.fn(() => {
    remaining = Math.max(0, remaining - 1);
    return remaining;
  });
  (engine as HostEngine).plan_ahead = plan_ahead;
  const host = new BrowserHost(options());
  await host.start();
  const tickTimer = timers.find((t) => t.every && !t.dead)!;
  tickTimer.f();
  expect(plan_ahead).toHaveBeenCalledTimes(1);
  expect(host.planAhead()).toBe(0);
  expect(plan_ahead).toHaveBeenCalledTimes(2);
  host.stop();
  expect(host.planAhead()).toBe(0);
  expect(plan_ahead).toHaveBeenCalledTimes(2);
});

it('rejects duplicate start() calls and resets phase to idle when announce() fails', async () => {
  let failOnce = true;
  const host = new BrowserHost(options({
    fetch: async () => {
      if (failOnce) {
        failOnce = false;
        return { ok: false, status: 503, json: async () => ({ error: 'full' }), text: async () => '' };
      }
      return { ok: true, status: 200, json: async () => ({ room: 'room-retry', host_key: 'k' }), text: async () => '' };
    },
  }));
  await expect(host.start()).rejects.toBeInstanceOf(RelayRefusal);
  expect(host.tunnelPhase).toBe('idle');

  // After a failed announce, a retry succeeds, and a duplicate start() while running is refused.
  const key = await host.start();
  expect(key).toEqual({ room: 'room-retry', host_key: 'k' });
  await expect(host.start()).rejects.toThrow(/already started/i);
  expect(tunnels).toHaveLength(1);
  host.stop();
});

it('handles malformed, null, empty, and non-JSON relay announce responses safely', async () => {
  // Non-OK response whose JSON body is `null` must produce RelayRefusal, not TypeError.
  const e = await refusalOf({
    fetch: async () => ({ ok: false, status: 500, json: async () => null, text: async () => 'null' }),
  });
  expect(e.kind).toBe('other');

  // OK responses with empty strings, arrays, null, or invalid JSON must be rejected.
  for (const badBody of [null, [], { room: '', host_key: 'k' }, { room: '   ', host_key: 'k' }, { room: 'r', host_key: '' }]) {
    const host = new BrowserHost(options({
      fetch: async () => ({ ok: true, status: 200, json: async () => badBody, text: async () => '' }),
    }));
    await expect(host.start()).rejects.toThrow(/Unexpected relay response/);
    expect(host.tunnelPhase).toBe('idle');
  }

  // Non-JSON 200 (e.g. captive portal HTML) rejects cleanly with Unexpected relay response.
  const htmlHost = new BrowserHost(options({
    fetch: async () => ({ ok: true, status: 200, json: async () => { throw new SyntaxError('Unexpected token <'); }, text: async () => '<html>' }),
  }));
  await expect(htmlHost.start()).rejects.toThrow(/Unexpected relay response/);
  expect(htmlHost.tunnelPhase).toBe('idle');

  // Extra untrusted fields in announce response are stripped from RoomKey.
  const protoBody = JSON.parse('{"room":"r1","host_key":"k1","__proto__":{"polluted":true},"extra":123}');
  const cleanHost = new BrowserHost(options({
    fetch: async () => ({ ok: true, status: 200, json: async () => protoBody, text: async () => '' }),
  }));
  const key = await cleanHost.start();
  expect(Object.keys(key).sort()).toEqual(['host_key', 'room']);
  expect(({} as Record<string, unknown>).polluted).toBeUndefined();
  cleanHost.stop();
});

it('isolates ws.send() and guest engine.receive() failures without aborting pump() or leaking guests', async () => {
  const saves: string[] = [];
  const host = new BrowserHost(options({ onSave: (s) => saves.push(s) }));
  await host.start();
  const t = tunnels[0];
  t.open();
  t.frame(7, KIND_OPEN);
  t.sent = [];

  // A throwing engine.receive on a guest frame closes and drops that guest without throwing out of onmessage.
  const origReceive = engine.receive.bind(engine);
  engine.receive = (conn: number, text: string) => {
    if (text === 'poison') throw new Error('bad guest frame');
    origReceive(conn, text);
  };
  expect(() => t.frame(7, KIND_DATA, 'poison')).not.toThrow();
  expect(t.frames().map((f) => [f.conn, f.kind])).toEqual([[7, KIND_CLOSE]]);
  expect(engine.disconnected).toEqual([1]);

  // A throwing ws.send during pump() or pingTimer must not skip onSave or crash timers.
  t.send = () => { throw new Error('socket write failed'); };
  engine.save = 'critical-save';
  t.frame(8, KIND_OPEN);
  expect(() => host.pump()).not.toThrow();
  expect(saves).toEqual(['critical-save']);
  expect(() => live(PING_MS, true)[0].f()).not.toThrow();
  host.stop();
});

it('always frees the engine and detaches socket listeners on stop(), and prevents use-after-free', async () => {
  const host = new BrowserHost(options({
    onTunnel: (state) => {
      if (state === 'closed') throw new Error('listener failed');
    },
  }));
  await host.start();
  const t = tunnels[0];
  t.open();
  expect(() => host.stop()).toThrow('listener failed');
  expect(engine.freed).toBe(true);
  expect(t.onopen).toBeNull();
  expect(t.onmessage).toBeNull();
  expect(t.onclose).toBeNull();
  expect(t.onerror).toBeNull();

  // Post-stop reads must never touch the freed engine.
  const saveSpy = vi.spyOn(engine, 'save_game');
  const statusSpy = vi.spyOn(engine, 'status');
  expect(host.saveGame()).toBeNull();
  expect(() => host.status()).toThrow(/stopped/i);
  expect(saveSpy).not.toHaveBeenCalled();
  expect(statusSpy).not.toHaveBeenCalled();
});

it('handles malformed fetch URLs and host.stop() triggered inside pump() during fetch()', async () => {
  let host!: BrowserHost;
  host = new BrowserHost(options({
    onSave: () => host.stop(),
  }));
  await host.start();
  const badUrl = await host.fetch('http://[::1');
  expect(badUrl.status).toBe(400);

  // /api/game sets save -> pump() fires onSave -> host.stop() frees engine; fetch must return 503 without calling engine.status().
  const statusSpy = vi.spyOn(engine, 'status');
  const res = await host.fetch('/api/game', { method: 'POST', body: '{}' });
  expect(res.status).toBe(503);
  expect(engine.freed).toBe(true);
  expect(statusSpy).not.toHaveBeenCalled();
});

it('normalizes wsBase schemes accurately without mangling uppercase or non-http prefixes', () => {
  expect(wsBase('https://relay.test/')).toBe('wss://relay.test');
  expect(wsBase('HTTPS://relay.test///')).toBe('wss://relay.test');
  expect(wsBase('HTTP://localhost:8787')).toBe('ws://localhost:8787');
  expect(wsBase('httpish://relay.test')).toBe('httpish://relay.test');
});

it('LoopbackSocket does not resurrect a socket closed synchronously during openLocal and emits onclose even if onmessage throws', async () => {
  const host = new BrowserHost(options());
  await host.start();

  // Case 1: engine closes connection immediately upon connect().
  const origConnect = engine.connect.bind(engine);
  engine.connect = () => {
    const id = origConnect();
    engine.out.set(id, { texts: ['rejected'], close: true });
    return id;
  };
  const sock1 = host.socket();
  const opened1 = vi.fn();
  const closed1 = vi.fn();
  const msgs1: string[] = [];
  sock1.onopen = opened1;
  sock1.onclose = closed1;
  sock1.onmessage = (ev) => msgs1.push(String(ev.data));
  await Promise.resolve();
  await Promise.resolve();
  expect(opened1).not.toHaveBeenCalled();
  expect(sock1.readyState).toBe(3);
  expect(msgs1).toEqual(['rejected']);
  expect(closed1).toHaveBeenCalledTimes(1);

  // Case 2: onmessage throws during a closing delivery — onclose must still fire once.
  engine.connect = origConnect;
  const sock2 = host.socket();
  const closed2 = vi.fn();
  sock2.onclose = closed2;
  await Promise.resolve();
  sock2.onmessage = () => { throw new Error('ui handler crashed'); };
  engine.out.set(2, { texts: ['bye'], close: true });
  const unhandled = vi.fn();
  const onReject = (err: unknown) => unhandled(err);
  process.on('uncaughtException', onReject);
  try {
    host.pump();
    await new Promise((r) => setTimeout(r, 0));
  } finally {
    process.off('uncaughtException', onReject);
  }
  expect(closed2).toHaveBeenCalledTimes(1);
  host.stop();
});

it('rejects a synchronous re-entrant start() from onTunnel(connecting) on resume and creates only one socket', async () => {
  let host!: BrowserHost;
  let reentrantPromise: Promise<unknown> | null = null;
  host = new BrowserHost(options({
    room: { room: 'resumed-room', host_key: 'resumed-key' },
    onTunnel: (state) => {
      if (state === 'connecting' && !reentrantPromise) {
        reentrantPromise = host.start();
      }
    },
  }));

  await host.start();
  expect(reentrantPromise).not.toBeNull();
  await expect(reentrantPromise).rejects.toThrow(/already started/i);
  expect(tunnels).toHaveLength(1);
  expect(host.tunnelPhase).toBe('connecting');
  host.stop();
});

it('resets tunnelPhase back to idle if onTunnel(connecting) throws synchronously on resume', async () => {
  let failOnce = true;
  const host = new BrowserHost(options({
    room: { room: 'resumed-room', host_key: 'resumed-key' },
    onTunnel: (state) => {
      if (state === 'connecting' && failOnce) {
        failOnce = false;
        throw new Error('listener boom');
      }
    },
  }));

  await expect(host.start()).rejects.toThrow('listener boom');
  expect(host.tunnelPhase).toBe('idle');
  expect(tunnels).toHaveLength(0);

  // Subsequent start() succeeds cleanly.
  await host.start();
  expect(tunnels).toHaveLength(1);
  expect(host.tunnelPhase).toBe('connecting');
  host.stop();
});

it('adds the host\'s own turn time before it hands over the record, and before the host\'s UI hears of the turn', async () => {
  const seen: string[] = [];
  let resolved: number | undefined;
  Object.assign(engine, {
    take_resolved_turn: () => { const t = resolved; resolved = undefined; return t; },
    record_turn_time: (...row: unknown[]) => { seen.push(`row ${row.join(' ')}`); },
  });
  const host = new BrowserHost(options({
    turnTime: (turn) => ({ turn, endedAt: 'now', activeSeconds: 5, era: 1, sessionId: 's', workloadJson: '{}' }),
    onRecording: () => seen.push('record'),
  }));
  const socket = host.socket();
  await Promise.resolve();
  socket.onmessage = () => seen.push('ui');
  resolved = 7;
  engine.recordings = ['r'];
  socket.send('ready');
  await Promise.resolve();
  expect(seen).toEqual(['row 7 now 5 1 s {}', 'record', 'ui']);
  socket.send('ping');
  expect(seen.filter((x) => x.startsWith('row'))).toHaveLength(1);
});
