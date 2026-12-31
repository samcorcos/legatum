import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { buildSetup, levelOf, newLobby, setDifficulty, setSlot } from './lobby';
import { StagingClient, StagingSettingsWriter, stagingEnabled, canTakeSeat, settingsAcknowledged, configFromLobby, everyoneReady, isValidStagingSnapshot, lobbyFromStaging, withOccupants, startStaging, closeStaging, type StagingState, type StagingServerMsg } from './staging';
import { rememberSeat, rememberedSeat } from './remote';
import { FakeSocket } from './test/fakeSocket';

function room(): StagingState {
  let l = newLobby('host', '77');
  l = setSlot({ ...l, mapSize: 'Small' }, 2, { kind: 'human' });
  const { seed, ...config } = configFromLobby(l);
  return { room_id: 'r1', config, seed, occupants: l.slots.map(() => null) };
}

describe('staging room model', () => {
  it('loads an older mixed-level room using its hardest AI seat for every AI', () => {
    const st = room();
    st.config.seats = st.config.seats.map((seat, i) => seat.kind === 'ai'
      ? { ...seat, difficulty: i === 3 ? 'Normal' : 'Easy' }
      : seat);
    const lobby = lobbyFromStaging(st);
    expect(levelOf(lobby)).toBe('Normal');
    expect(lobby.slots.filter((seat) => seat.kind === 'ai').every((seat) => levelOf(seat) === 'Normal')).toBe(true);
    expect(configFromLobby(lobby).seats.filter((seat) => seat.kind === 'ai').every((seat) => seat.difficulty === 'Normal')).toBe(true);
  });

  it('carries Training to the server and back with the developer switch on, and omits it for every other level', () => {
    vi.stubGlobal('localStorage', { getItem: (key: string) => key === 'legatum.dev.training' ? '1' : null, setItem: () => undefined, removeItem: () => undefined });
    const l = setDifficulty(setSlot(newLobby('host', '77'), 1, { kind: 'ai' }), 'Training');
    const config = configFromLobby(l);
    expect(config.seats[1]).toMatchObject({ kind: 'ai', difficulty: 'Hard', search: true });
    expect(config.seats[0]).not.toHaveProperty('search');
    expect(configFromLobby(setDifficulty(l, 'Hard')).seats[1]).not.toHaveProperty('search');
    const { seed, ...rest } = config;
    const back = lobbyFromStaging({ room_id: 'r', config: rest, seed, occupants: l.slots.map(() => null) });
    expect(levelOf(back)).toBe('Training');
    expect(levelOf(back.slots[1])).toBe('Training');
    vi.unstubAllGlobals();
  });

  it('a room that says Training reads as Normal for players, and is sent on as Normal', () => {
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
    try {
      const l = setSlot(newLobby('host', '77'), 1, { kind: 'ai' });
      const { seed, ...config } = configFromLobby(l);
      const seats = config.seats.map((s) => s.kind === 'ai' ? { ...s, difficulty: 'Hard' as const, search: true } : s);
      const back = lobbyFromStaging({ room_id: 'r', config: { ...config, seats }, seed, occupants: l.slots.map(() => null) });
      expect(levelOf(back)).toBe('Hard');
      expect(back.slots.every((s) => !s.search)).toBe(true);
      expect(configFromLobby(back).seats.every((s) => !('search' in s))).toBe(true);
      expect(buildSetup(back).players.some((p) => p.search)).toBe(false);
    } finally { vi.unstubAllGlobals(); }
  });

  it('defaults on for servers advertising staging and honors explicit opt-outs', () => {
    vi.stubGlobal('location', { search: '' });
    vi.stubGlobal('localStorage', { getItem: () => null });
    try {
      expect(stagingEnabled({ staging: null })).toBe(true);
      expect(stagingEnabled({})).toBe(false);
      expect(stagingEnabled(null)).toBe(false);
      vi.stubGlobal('location', { search: '?staging=0' });
      expect(stagingEnabled({ staging: null })).toBe(false);
      vi.stubGlobal('localStorage', { getItem: () => '0' });
      vi.stubGlobal('location', { search: '' });
      expect(stagingEnabled({ staging: null })).toBe(false);
      vi.stubGlobal('location', { search: '?staging=1' });
      expect(stagingEnabled({ staging: null })).toBe(true);
    } finally { vi.unstubAllGlobals(); }
  });
  it('only offers empty open seats; disconnected reservations need a credential', () => {
    const st = room();
    st.occupants[1] = { name: 'Alice', faction: 'India', connected: false, ready: false, is_host: false };
    expect(canTakeSeat(st, 1)).toBe(false);
    st.occupants[1]!.connected = true;
    expect(canTakeSeat(st, 1)).toBe(false);
    expect(canTakeSeat(st, 0)).toBe(false);
    expect(canTakeSeat(st, 3)).toBe(false);
  });

  it('requires the exact edit acknowledgment and current server settings before Ready can enable Start', () => {
    const st = room();
    st.occupants = st.config.seats.map((s) => s.kind === 'open' || s.kind === 'host'
      ? { name: s.name, faction: s.faction, connected: true, ready: true, is_host: s.kind === 'host' } : null);
    const old = { ...st.config, seed: st.seed! };
    const edited = { ...old, seed: '6' };
    expect(settingsAcknowledged(edited, old, st)).toBe(false); // before the debounce
    expect(settingsAcknowledged(edited, edited, st)).toBe(false); // old broadcast
    const { seed, ...settings } = edited;
    st.config = settings;
    st.seed = seed;
    st.occupants.forEach((o) => { if (o) o.ready = false; });
    expect(settingsAcknowledged(edited, edited, st)).toBe(true);
    expect(everyoneReady(st)).toBe(false); // settings changes require new Ready
    st.occupants.forEach((o) => { if (o) o.ready = true; });
    expect(everyoneReady(st)).toBe(true);
    expect(settingsAcknowledged({ ...old }, old, st)).toBe(false); // reverting isn't acknowledgment
  });
  it('maps lobby seats to room seats and back', () => {
    const st = room();
    expect(st.config.seats.slice(0, 4).map((s) => s.kind)).toEqual(['host', 'open', 'open', 'ai']);
    expect([st.config.width, st.config.height, st.config.turn_limit]).toEqual([40, 26, null]);
    const back = lobbyFromStaging(st);
    expect(back.slots.slice(0, 4).map((s) => s.kind)).toEqual(['you', 'human', 'human', 'ai']);
    expect([back.mapSize, back.seed]).toEqual(['Small', '77']);
  });

  it('preserves custom dimensions through team edits and game setup until the size changes', () => {
    const st = room();
    st.config = { ...st.config, width: 64, height: 48 };
    const lobby = setSlot(lobbyFromStaging(st, false), 1, { team: 0 });
    expect(configFromLobby(lobby)).toMatchObject({ width: 64, height: 48 });
    expect(buildSetup(lobby)).toMatchObject({ width: 64, height: 48 });
    expect(configFromLobby({ ...lobby, mapSize: 'Small' })).toMatchObject({ width: 40, height: 26 });
  });

  it('is ready only when every open seat is taken, connected and Ready', () => {
    const st = room();
    const occ = (ready: boolean, connected = true) => ({ name: 'X', faction: 'India' as const, connected, ready, is_host: false });
    st.occupants[0] = { ...occ(false), is_host: true };
    expect(everyoneReady(st)).toBe(false);
    st.occupants[1] = occ(true);
    st.occupants[2] = occ(false);
    expect(everyoneReady(st)).toBe(false);
    st.occupants[2] = occ(true, false);
    expect(everyoneReady(st)).toBe(false);
    st.occupants[2] = occ(true);
    expect(everyoneReady(st)).toBe(true);
    const shown = withOccupants(newLobby('host', '77'), st);
    expect(shown.slots[1]).toMatchObject({ name: 'X', faction: 'India' });
    expect(shown.slots[0].name).toBe('Player 1');
  });
});

describe('host settings writes', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

  it('serializes rapid edits and acknowledges only the newest response', async () => {
    const acknowledge = vi.fn();
    let finish: (() => void) | undefined;
    const write = vi.fn(() => new Promise<void>((resolve) => { finish = resolve; }));
    const writer = new StagingSettingsWriter(acknowledge, vi.fn(), write);
    const original = { ...room().config, seed: room().seed! };
    writer.update(original);
    await vi.advanceTimersByTimeAsync(250);
    const firstFinish = finish!;
    writer.update({ ...original, seed: '6' });
    await vi.advanceTimersByTimeAsync(250);
    const latest = { ...original }; // revert while the first request is still in flight
    writer.update(latest);
    await vi.advanceTimersByTimeAsync(250);
    expect(write).toHaveBeenCalledTimes(1);
    firstFinish();
    await vi.advanceTimersByTimeAsync(0);
    expect(acknowledge).not.toHaveBeenCalled();
    expect(write).toHaveBeenCalledTimes(2);
    expect(write.mock.calls[1]).toEqual([latest]);
    finish!();
    await vi.advanceTimersByTimeAsync(0);
    expect(acknowledge).toHaveBeenCalledExactlyOnceWith(latest);
    await writer.stop();
  });

  it('does not acknowledge failures, and drains an in-flight write before closing', async () => {
    const acknowledge = vi.fn();
    const failed = vi.fn();
    let finish: (() => void) | undefined;
    const write = vi.fn().mockRejectedValueOnce(new Error('offline')).mockImplementation(() => new Promise<void>((resolve) => { finish = resolve; }));
    const writer = new StagingSettingsWriter(acknowledge, failed, write);
    writer.update({ ...room().config, seed: room().seed! });
    await vi.advanceTimersByTimeAsync(250);
    expect(failed).toHaveBeenCalledOnce();
    writer.update({ ...room().config, seed: room().seed! });
    await vi.advanceTimersByTimeAsync(250);
    const closed = vi.fn();
    const stopped = writer.stop().then(closed);
    expect(closed).not.toHaveBeenCalled();
    finish!();
    await stopped;
    expect(acknowledge).not.toHaveBeenCalled();
    expect(closed).toHaveBeenCalledOnce();
  });

  it('sends the required JSON content type on the bodyless Start POST', async () => {
    const fetch = vi.fn().mockResolvedValue({ ok: true, text: async () => '{}' });
    vi.stubGlobal('fetch', fetch);
    await startStaging();
    expect(fetch).toHaveBeenCalledWith('/api/staging/start', expect.objectContaining({ method: 'POST', headers: { 'content-type': 'application/json' } }));
  });

  it('preserves HTTP status and structured code when closeStaging fails with server text', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValueOnce({ ok: false, status: 404, text: async () => 'Gone' })
      .mockResolvedValueOnce({ ok: false, status: 503, text: async () => JSON.stringify({ code: 'offline', message: 'Try again' }) }));
    await expect(closeStaging()).rejects.toMatchObject({ message: 'Gone', status: 404 });
    await expect(closeStaging()).rejects.toMatchObject({ message: 'Try again', status: 503, code: 'offline' });
  });
});

describe('StagingClient', () => {
  let sockets: FakeSocket[];
  const make = (events = {}) =>
    new StagingClient(events, 'ws://h/ws', (url) => {
      const s = new FakeSocket(url);
      sockets.push(s);
      return s;
    });
  beforeEach(() => {
    vi.useFakeTimers();
    sockets = [];
    const stored = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (key: string) => stored.get(key) ?? null,
      setItem: (key: string, value: string) => stored.set(key, value),
      removeItem: (key: string) => stored.delete(key),
    });
  });
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

  it('watches on open, takes and updates its seat, and re-takes it after a reconnect', () => {
    const states: StagingState[] = [];
    const c = make({ state: (s: StagingState) => states.push(s) });
    c.connect();
    sockets[0].open();
    expect(sockets[0].sent).toEqual([{ type: 'staging_watch' }]);
    c.take(2, 'Ben');
    sockets[0].push({ type: 'staging_taken', room_id: 'r1', seat: 2, token: 'secret' });
    c.update({ faction: 'Byzantium' });
    c.ready(true);
    expect(sockets[0].types()).toEqual(['staging_watch', 'staging_take', 'staging_update', 'staging_ready']);
    const occupied = room();
    occupied.occupants[2] = { name: 'Ben', faction: 'Byzantium', connected: true, ready: true, is_host: false };
    sockets[0].onmessage?.({ data: JSON.stringify({ type: 'staging', state: occupied }) });
    expect(states).toHaveLength(1);
    sockets[0].drop();
    vi.advanceTimersByTime(1000);
    sockets[1].open();
    expect(sockets[1].sent).toEqual([{ type: 'staging_watch' }, { type: 'staging_take', seat: 2, name: 'Ben', token: 'secret' }]);
  });

  it('hands over on start and forgets a lost or refused seat', () => {
    const log: string[] = [];
    const c = make({
      started: (seat: number) => log.push(`started ${seat}`),
      seatLost: () => log.push('lost'),
      error: (m: string) => log.push(`error ${m}`),
    });
    c.connect();
    sockets[0].open();
    c.take(1, 'Ben');
    sockets[0].onmessage?.({ data: JSON.stringify({ type: 'error', code: 'seat_occupied', message: 'taken' }) });
    expect(c.seat).toBeNull();
    c.take(2, 'Ben');
    sockets[0].onmessage?.({ data: JSON.stringify({ type: 'staging_seat_lost', message: 'changed' }) });
    expect(c.seat).toBeNull();
    sockets[0].onmessage?.({ data: JSON.stringify({ type: 'staging_started', game_id: 'g', seat: 1, token: 'secret' }) });
    expect(log).toEqual(['error taken', 'lost', 'started 1']);
    vi.advanceTimersByTime(5000);
    expect(sockets).toHaveLength(1); // no reconnect after the hand-over
  });

  it('keeps host edits made while connecting and ignores retired sockets', () => {
    const state = vi.fn();
    const c = make({ state });
    c.connect();
    c.take(0, 'Host');
    c.update({ faction: 'Byzantium' });
    sockets[0].open();
    expect(sockets[0].sent).toEqual([
      { type: 'staging_watch' }, { type: 'staging_take', seat: 0, name: 'Host' },
      { type: 'staging_update', faction: 'Byzantium' },
    ]);
    c.disconnect();
    const occupied = room();
    occupied.occupants[2] = { name: 'Ben', faction: 'Byzantium', connected: true, ready: true, is_host: false };
    sockets[0].onmessage?.({ data: JSON.stringify({ type: 'staging', state: occupied }) });
    expect(state).not.toHaveBeenCalled();
  });

  it('rejects leaving while disconnected and keeps the credential for reconnect', () => {
    const connection = vi.fn();
    const c = make({ connection });
    c.connect(); sockets[0].open(); c.take(1, 'Alice');
    sockets[0].push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    sockets[0].drop();
    expect(connection).toHaveBeenLastCalledWith(false);
    expect(c.leave()).toBe(false);
    expect(c.seat).toBe(1);
    expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'secret', room: 'http://h' });
    expect(sockets[0].types()).not.toContain('staging_leave');
    vi.advanceTimersByTime(1000); sockets[1].open();
    expect(sockets[1].sent).toEqual([{ type: 'staging_watch' }, { type: 'staging_take', seat: 1, name: 'Alice', token: 'secret' }]);
    expect(connection).toHaveBeenLastCalledWith(true);
    c.disconnect();
  });

  it.each([false, true])('recovers a lost leave acknowledgment without forgetting ownership prematurely (released=%s)', (released) => {
    const c = make();
    c.connect(); sockets[0].open(); c.take(1, 'Alice');
    sockets[0].push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    expect(c.leave()).toBe(true);
    sockets[0].drop();
    expect(c.seat).toBe(1);
    expect(rememberedSeat()?.token).toBe('secret');
    vi.advanceTimersByTime(1000); sockets[1].open();
    expect(sockets[1].sent.at(-1)).toEqual({ type: 'staging_take', seat: 1, name: 'Alice', token: 'secret' });
    sockets[0].push({ type: 'staging_left', room_id: 'r1' }); // Retired socket cannot clear ownership.
    expect(rememberedSeat()?.token).toBe('secret');
    if (released) {
      sockets[1].push({ type: 'error', code: 'seat_expired', message: 'Take an open seat to join again.' });
      expect(c.seat).toBeNull();
      expect(rememberedSeat()).toBeNull();
    } else {
      sockets[1].push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
      expect(c.leave()).toBe(true); // Retry is explicit.
      expect(rememberedSeat()?.token).toBe('secret');
      sockets[1].push({ type: 'staging_left', room_id: 'r1' });
      expect(c.seat).toBeNull();
      expect(rememberedSeat()).toBeNull();
    }
    c.disconnect();
  });
});


describe('staging credential persistence', () => {
  beforeEach(() => {
    const values = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  it('restores a seat after reload and persists the compacted handoff before notifying the store', () => {
    const first = new FakeSocket('ws://h/ws');
    const client = new StagingClient({}, first.url, () => first);
    client.connect(); first.open();
    client.take(3, 'Alice');
    expect(rememberedSeat()).toBeNull(); // A requested seat is not a credential grant.
    first.push({ type: 'staging_taken', room_id: 'r1', seat: 3, token: 'secret' });
    client.update({ name: 'Alice II' });
    client.disconnect();
    const second = new FakeSocket('ws://h/ws');
    const started = vi.fn(() => {
      expect(rememberedSeat()).toEqual({ seat: 1, name: 'Alice II', gameId: 'game', token: 'secret', room: 'http://h' });
    });
    const reload = new StagingClient({ started }, second.url, () => second);
    reload.connect(); second.open();
    expect(second.sent).toEqual([{ type: 'staging_watch' }, { type: 'staging_take', seat: 3, name: 'Alice II', token: 'secret' }]);
    second.push({ type: 'staging_started', game_id: 'game', seat: 1, token: 'secret' });
    expect(started).toHaveBeenCalledWith(1, 'game', 'secret');
  });

  it('ignores a room whose faction list names anything but a faction', () => {
    const socket = new FakeSocket('ws://h/ws');
    const state = vi.fn();
    const client = new StagingClient({ state }, socket.url, () => socket);
    client.connect(); socket.open();
    const room = (human_factions?: unknown) => ({ type: 'staging', state: { room_id: 'r1', config: { width: 48, height: 32, turn_limit: null, seats: [], human_factions }, occupants: [] } }) as unknown as StagingServerMsg;
    for (const bad of [['Random'], ['Nowhere'], 'Rome', null]) socket.push(room(bad));
    expect(state).not.toHaveBeenCalled();
    for (const good of [undefined, [], ['Rome']]) socket.push(room(good));
    expect(state).toHaveBeenCalledTimes(3);
  });

  it('does not take a staging seat with a credential saved for another room', () => {
    rememberSeat({ seat: 1, name: 'Alice', gameId: null, roomId: 'r1', token: 'secret', room: 'https://relay.test/rooms/a' });
    const socket = new FakeSocket('wss://relay.test/rooms/b/ws');
    const client = new StagingClient({}, socket.url, () => socket);
    client.connect();
    socket.open();
    expect(socket.types()).toEqual(['staging_watch']);
    expect(socket.types()).not.toContain('staging_take');
    expect(socket.sent.some((frame) => JSON.stringify(frame).includes('secret'))).toBe(false);
    client.disconnect();
  });

  it('takes a staging seat with a credential saved for the same room', () => {
    rememberSeat({ seat: 1, name: 'Alice', gameId: null, roomId: 'r1', token: 'secret', room: 'https://relay.test/rooms/a' });
    const socket = new FakeSocket('wss://relay.test/rooms/a/ws');
    const client = new StagingClient({}, socket.url, () => socket);
    client.connect();
    socket.open();
    expect(socket.sent).toEqual([
      { type: 'staging_watch' },
      { type: 'staging_take', seat: 1, name: 'Alice', token: 'secret' },
    ]);
    client.disconnect();
  });

  it.each(['staging_seat_lost', 'staging_closed', 'leave'] as const)('forgets the credential on %s', (type) => {
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({}, socket.url, () => socket);
    client.connect(); socket.open(); client.take(1, 'Alice');
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    if (type === 'leave') {
      expect(client.leave()).toBe(true);
      expect(rememberedSeat()?.token).toBe('secret');
      socket.push({ type: 'staging_left', room_id: 'r1' });
    }
    else socket.push({ type, message: 'Closed' });
    expect(rememberedSeat()).toBeNull();
    expect(client.seat).toBeNull();
    client.disconnect();
  });

  it.each(['staging_closed', 'staging_seat_lost', 'leave'] as const)('keeps a left game credential when an unrelated room reports %s', (type) => {
    const saved = { seat: 1, name: 'Alice', gameId: 'running-game', token: 'game-secret', autoJoin: false, room: 'http://h' };
    rememberSeat(saved);
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({}, socket.url, () => socket);
    client.connect(); socket.open();
    socket.push({ type: 'staging', state: room() });
    expect(socket.sent).toEqual([{ type: 'staging_watch' }]);
    if (type === 'leave') client.leave();
    else socket.push({ type, message: 'Closed' });
    expect(rememberedSeat()).toEqual(saved);
    expect(client.seat).toBeNull();
    client.disconnect();
  });

  it('shows Hidden when the public room has no seed', () => {
    const st = room();
    delete st.seed;
    expect(lobbyFromStaging(st).seed).toBe('Hidden');
  });

  it('waits for its own reliable leave acknowledgment even if snapshots skip the empty seat', () => {
    const socket = new FakeSocket('ws://h/ws');
    const left = vi.fn();
    const client = new StagingClient({ left }, socket.url, () => socket);
    client.connect(); socket.open(); client.take(1, 'Alice');
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    expect(client.leave()).toBe(true);
    expect(client.leave()).toBe(false); // Do not queue duplicate releases.
    socket.push({ type: 'staging_left', room_id: 'different-room' });
    const state = room();
    state.occupants[1] = { name: 'New player', faction: 'Byzantium', ready: false, connected: true, is_host: false };
    socket.push({ type: 'staging', state });
    expect(client.seat).toBe(1);
    expect(rememberedSeat()?.token).toBe('secret');
    socket.push({ type: 'staging_left', room_id: 'r1' });
    expect(rememberedSeat()).toBeNull();
    expect(client.seat).toBeNull();
    expect(left).toHaveBeenCalledOnce();
    client.disconnect();
  });

  it('forgets an expired reservation so a new claim omits the old credential', () => {
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({}, socket.url, () => socket);
    client.connect(); socket.open(); client.take(1, 'Alice');
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'old-token' });
    socket.push({ type: 'error', code: 'seat_expired', message: 'Take an open seat to join again.' });
    expect(rememberedSeat()).toBeNull();
    expect(client.seat).toBeNull();
    client.take(1, 'Alice');
    expect(socket.sent.at(-1)).toEqual({ type: 'staging_take', seat: 1, name: 'Alice' });
    client.disconnect();
  });

  it.each(['seat_connected', 'not_releasable'])('keeps the host reservation when release is refused with %s', (code) => {
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({}, socket.url, () => socket, true);
    client.connect(); socket.open(); client.take(0, 'Host');
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 0, token: 'host-token' });
    client.release(1);
    socket.push({ type: 'error', code, message: 'That seat cannot be opened.' });
    expect(client.seat).toBe(0);
    expect(rememberedSeat()).toMatchObject({ seat: 0, roomId: 'r1', token: 'host-token' });
    client.disconnect();
  });

  it('refuses leave() before staging_taken so leaving cannot deadlock', () => {
    const leavingEvents: boolean[] = [];
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({ leaving: (v) => leavingEvents.push(v) }, socket.url, () => socket);
    client.connect();
    socket.open();
    client.take(1, 'Alice');
    expect(client.seatPhase).toBe('claiming');
    expect(client.leave()).toBe(false);
    expect(client.seatPhase).toBe('claiming');
    expect(leavingEvents).not.toContain(true);
    expect(socket.types()).not.toContain('staging_leave');
    // Once confirmed, leave() works normally.
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    expect(client.seatPhase).toBe('seated');
    expect(client.leave()).toBe(true);
    expect(client.seatPhase).toBe('leaving');
    expect(leavingEvents.at(-1)).toBe(true);
    socket.push({ type: 'staging_left', room_id: 'r1' });
    expect(client.seatPhase).toBe('watching');
    client.disconnect();
  });

  it('clears pendingUpdate on forget() and disconnect()', () => {
    const sockets: FakeSocket[] = [];
    const client = new StagingClient({}, 'ws://h/ws', (url) => {
      const s = new FakeSocket(url);
      sockets.push(s);
      return s;
    });
    // disconnect() clears pendingUpdate before open.
    client.connect();
    client.take(1, 'Alice');
    client.update({ faction: 'Byzantium' });
    client.disconnect();
    client.connect();
    sockets[1].open();
    expect(sockets[1].types()).not.toContain('staging_update');

    // forget() (e.g. staging_closed while disconnected) clears pendingUpdate.
    sockets[1].push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    sockets[1].drop();
    client.update({ faction: 'India' });
    sockets[1].open(); // retired, ignored
    client.connect();
    sockets[2].open();
    // Reconnect after drop sent pendingUpdate; now queue another while connecting and forget before open.
    client.disconnect();
    client.connect();
    client.take(1, 'Alice');
    client.update({ faction: 'Mongols' });
    sockets[3].push({ type: 'staging_seat_lost', message: 'lost' });
    sockets[3].open();
    expect(sockets[3].types()).toEqual(['staging_watch']);
    client.disconnect();
  });

  it.each(['join_code_needed', 'wrong_join_code', 'join_code_busy', 'too_many_codes'] as const)(
    'cleans up roomId, seat phase, and stored room credential on %s',
    (code) => {
      rememberSeat({ seat: 1, name: 'Alice', gameId: null, roomId: 'r1', token: 'old-token', room: 'http://h' });
      const socket = new FakeSocket('ws://h/ws');
      const client = new StagingClient({}, socket.url, () => socket);
      client.connect();
      socket.open();
      socket.push({ type: 'error', code, message: 'code error' });
      expect(client.seat).toBeNull();
      expect(client.seatPhase).toBe('watching');
      expect(rememberedSeat()).toBeNull();
      client.disconnect();
    },
  );

  it('clears reconnect and ping timers cleanly on disconnect()', () => {
    vi.useFakeTimers();
    try {
      const sockets: FakeSocket[] = [];
      const client = new StagingClient({}, 'ws://h/ws', (url) => {
        const s = new FakeSocket(url);
        sockets.push(s);
        return s;
      });
      client.connect();
      expect(client.socketPhase).toBe('connecting');
      sockets[0].open();
      expect(client.socketPhase).toBe('open');
      sockets[0].drop();
      expect(client.socketPhase).toBe('reconnecting');
      client.disconnect();
      expect(client.socketPhase).toBe('stopped');
      vi.advanceTimersByTime(60_000);
      expect(sockets).toHaveLength(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it('ignores duplicate take() calls while claiming or seated and clears claiming on confirmation or rejection', () => {
    const claimingEvents: boolean[] = [];
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({ claiming: (v) => claimingEvents.push(v) }, socket.url, () => socket);
    client.connect();
    socket.open();

    expect(client.take(1, 'Alice')).toBe(true);
    expect(client.take(1, 'Alice')).toBe(false);
    expect(client.take(2, 'Alice')).toBe(false);
    expect(socket.sent.filter((m) => m.type === 'staging_take')).toHaveLength(1);
    expect(claimingEvents).toEqual([true]);

    // Confirmed: seated and claiming cleared; further take() while seated is also ignored.
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'secret' });
    expect(client.seatPhase).toBe('seated');
    expect(claimingEvents).toEqual([true, false]);
    expect(client.take(2, 'Alice')).toBe(false);
    expect(socket.sent.filter((m) => m.type === 'staging_take')).toHaveLength(1);
    expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'secret' });

    // Leave, then claim again and get rejected: claiming clears so retry works.
    expect(client.leave()).toBe(true);
    socket.push({ type: 'staging_left', room_id: 'r1' });
    expect(client.take(2, 'Alice')).toBe(true);
    expect(client.seatPhase).toBe('claiming');
    socket.push({ type: 'error', code: 'seat_occupied', message: 'Taken' });
    expect(client.seatPhase).toBe('watching');
    expect(claimingEvents).toEqual([true, false, true, false]);
    expect(client.take(2, 'Alice')).toBe(true);
    expect(socket.sent.filter((m) => m.type === 'staging_take')).toHaveLength(3);
    client.disconnect();
  });

  it('reconciles a confirmed missing occupant back to watching while preserving in-flight claims', () => {
    const claimingEvents: boolean[] = [];
    const socket = new FakeSocket('ws://h/ws');
    const client = new StagingClient({ claiming: (v) => claimingEvents.push(v) }, socket.url, () => socket);
    client.connect();
    socket.open();

    // Start claiming seat 1; an empty snapshot before staging_taken must preserve the in-flight claim.
    expect(client.take(1, 'Alice')).toBe(true);
    expect(client.seatPhase).toBe('claiming');
    socket.push({ type: 'staging', state: room() });
    expect(client.seatPhase).toBe('claiming');
    expect(client.seat).toBe(1);

    // Confirm seat 1 and deliver a snapshot with seat 1 occupied.
    socket.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'tok-1' });
    const occupied = room();
    occupied.occupants[1] = { name: 'Alice', faction: 'India', connected: true, ready: false, is_host: false };
    socket.push({ type: 'staging', state: occupied });
    expect(client.seatPhase).toBe('seated');
    expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'tok-1' });

    // Deliver a subsequent snapshot of the same room where seat 1's occupant is missing.
    socket.push({ type: 'staging', state: room() });
    expect(client.seatPhase).toBe('watching');
    expect(client.seat).toBeNull();
    expect(rememberedSeat()).toBeNull();

    // A new claim on another open seat succeeds cleanly without reusing the stale token.
    expect(client.take(2, 'Alice')).toBe(true);
    expect(client.seatPhase).toBe('claiming');
    expect(socket.sent.at(-1)).toEqual({ type: 'staging_take', seat: 2, name: 'Alice' });
    expect(claimingEvents).toEqual([true, false, true]);
    client.disconnect();
  });

  it('does not install a reconnect timer when an onclose listener calls disconnect() or connect()', () => {
    vi.useFakeTimers();
    try {
      // Case 1: connection(false) callback calls disconnect().
      const sockets1: FakeSocket[] = [];
      let stopOnDrop = false;
      const client1 = new StagingClient({
        connection: (connected) => {
          if (!connected && stopOnDrop) {
            stopOnDrop = false;
            client1.disconnect();
          }
        },
      }, 'ws://h/ws', (url) => {
        const s = new FakeSocket(url);
        sockets1.push(s);
        return s;
      });
      client1.connect();
      sockets1[0].open();
      stopOnDrop = true;
      sockets1[0].drop();
      expect(client1.socketPhase).toBe('stopped');
      vi.advanceTimersByTime(60_000);
      expect(sockets1).toHaveLength(1);
      expect(sockets1[0].types().filter((t) => t === 'ping')).toHaveLength(0);

      // Case 2: leaving(false) callback calls disconnect().
      const sockets2: FakeSocket[] = [];
      let stopOnLeaving = false;
      const client2 = new StagingClient({
        leaving: (leaving) => {
          if (!leaving && stopOnLeaving) {
            stopOnLeaving = false;
            client2.disconnect();
          }
        },
      }, 'ws://h/ws', (url) => {
        const s = new FakeSocket(url);
        sockets2.push(s);
        return s;
      });
      client2.connect();
      sockets2[0].open();
      stopOnLeaving = true;
      sockets2[0].drop();
      expect(client2.socketPhase).toBe('stopped');
      vi.advanceTimersByTime(60_000);
      expect(sockets2).toHaveLength(1);

      // Case 3: connection(false) callback starts a replacement connection.
      const sockets3: FakeSocket[] = [];
      let reconnectImmediately = false;
      const client3 = new StagingClient({
        connection: (connected) => {
          if (!connected && reconnectImmediately) {
            reconnectImmediately = false;
            client3.connect();
          }
        },
      }, 'ws://h/ws', (url) => {
        const s = new FakeSocket(url);
        sockets3.push(s);
        return s;
      });
      client3.connect();
      sockets3[0].open();
      reconnectImmediately = true;
      sockets3[0].drop();
      expect(sockets3).toHaveLength(2);
      expect(client3.socketPhase).toBe('connecting');
      sockets3[1].open();
      expect(client3.socketPhase).toBe('open');
      vi.advanceTimersByTime(10_000);
      expect(sockets3).toHaveLength(2); // Old onclose did not overwrite the replacement connection.
      client3.disconnect();
    } finally {
      vi.useRealTimers();
    }
  });

  it('tracks confirmedRoomId and taken() across seat phases, reconnects, disconnect, and malformed snapshots', () => {
    vi.useFakeTimers();
    try {
      const taken: Array<[number, string]> = [];
      const sockets: FakeSocket[] = [];
      const client = new StagingClient({ taken: (seat, roomId) => taken.push([seat, roomId]) }, 'ws://h/ws', (url) => {
        const s = new FakeSocket(url);
        sockets.push(s);
        return s;
      });
      client.connect();
      sockets[0].open();
      expect(client.confirmedRoomId).toBeNull();

      expect(client.take(1, 'Alice')).toBe(true);
      expect(client.seatPhase).toBe('claiming');
      expect(client.confirmedRoomId).toBeNull();

      sockets[0].push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'tok-1' });
      expect(client.seatPhase).toBe('seated');
      expect(client.confirmedRoomId).toBe('r1');
      expect(taken).toEqual([[1, 'r1']]);

      // A malformed snapshot with missing, empty, falsy, or invalid-config occupants must not throw or wipe the confirmed seat.
      sockets[0].push({ type: 'staging', state: { room_id: 'r1', config: { width: 40, height: 26, turn_limit: null, seats: [] }, occupants: [] } });
      sockets[0].push({ type: 'staging', state: { room_id: 'r1', config: { width: 40, height: 26, turn_limit: null, seats: [] } } as unknown as StagingState });
      const falsyOccupant = {
        room_id: 'r1',
        seed: '77',
        config: {
          width: 40, height: 26, turn_limit: null,
          seats: [
            { kind: 'host', name: 'Host', faction: 'Byzantium', team: 0, difficulty: 'Normal' },
            { kind: 'open', name: 'Guest', faction: 'Random', team: 1, difficulty: 'Normal' },
          ],
        },
        occupants: [null, false],
      };
      expect(isValidStagingSnapshot(falsyOccupant)).toBe(false);
      sockets[0].push({ type: 'staging', state: falsyOccupant as unknown as StagingState });
      const malformedConfigNullOccupants = {
        room_id: 'r1',
        seed: '77',
        config: {
          width: 0, height: 26, turn_limit: null,
          seats: [
            { kind: 'host', name: 'Host', faction: 'Byzantium', team: 0, difficulty: 'Normal' },
            { kind: 'open', name: 'Guest', faction: 'Random', team: 1, difficulty: 'Normal' },
          ],
        },
        occupants: [null, null],
      };
      expect(isValidStagingSnapshot(malformedConfigNullOccupants)).toBe(false);
      sockets[0].push({ type: 'staging', state: malformedConfigNullOccupants as unknown as StagingState });
      expect(client.seatPhase).toBe('seated');
      expect(client.confirmedRoomId).toBe('r1');
      expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'tok-1' });

      // Dropping the connection demotes seated -> claiming and clears confirmedRoomId until re-confirmed.
      sockets[0].drop();
      expect(client.seatPhase).toBe('claiming');
      expect(client.confirmedRoomId).toBeNull();

      vi.advanceTimersByTime(1000);
      sockets[1].open();
      sockets[1].push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'tok-1' });
      expect(client.seatPhase).toBe('seated');
      expect(client.confirmedRoomId).toBe('r1');
      expect(taken).toEqual([[1, 'r1'], [1, 'r1']]);

      // disconnect() also clears confirmedRoomId on the inactive socket.
      client.disconnect();
      expect(client.seatPhase).toBe('claiming');
      expect(client.confirmedRoomId).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});

it('waits for the timer setting to be acknowledged and hydrates it for guests', () => {
  const st = room();
  st.occupants[0] = { name: st.config.seats[0].name, faction: st.config.seats[0].faction, connected: true, ready: true, is_host: true };
  const edited = { ...st.config, seed: st.seed!, turn_timer_seconds: 120 };
  expect(settingsAcknowledged(edited, edited, st)).toBe(false);
  st.config.turn_timer_seconds = 120;
  expect(settingsAcknowledged(edited, edited, st)).toBe(true);
  expect(lobbyFromStaging(st).turnTimerSeconds).toBe(120);
});

it('acknowledges the host by the name the room stores, so a double space or an emoji with a joiner still matches', () => {
  for (const [typed, stored] of [['Ada  Lovelace', 'Ada Lovelace'], ['👩‍💻 Kim', '👩💻 Kim'], [' Ada\tLovelace ', 'Ada Lovelace'], ['​', 'Player']]) {
    const st = room();
    st.config.seats[0] = { ...st.config.seats[0], name: typed };
    st.occupants[0] = { name: stored, faction: st.config.seats[0].faction, connected: true, ready: true, is_host: true };
    const config = { ...st.config, seed: st.seed! };
    expect(settingsAcknowledged(config, config, st)).toBe(true);
  }
});
