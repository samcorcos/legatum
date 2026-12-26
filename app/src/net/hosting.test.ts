import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fetchStatus, hostingHere } from '../remote';
import { setOnlineApi } from '../platform/online';
import { useGame } from '../store';
import type { HostEngine } from './browserHost';

const createdEngines: { freed: boolean; joinCode?: string | null }[] = [];
let wasmQueue: Array<{ resolve: () => void }> = [];

vi.mock('../wasmClient', () => ({
  loadWasmPackage: () => new Promise((resolve) => {
    const finish = () => resolve({
      BrowserHost: class FakeWasmHost implements HostEngine {
        freed = false;
        joinCode: string | null | undefined;
        constructor() { createdEngines.push(this); }
        connect() { return 1; }
        receive() {}
        disconnect() {}
        tick() {}
        drain() { return '[]'; }
        status() { return '{"mode":"server","has_game":false,"turn":0,"seats":[],"is_local":true}'; }
        summary() { return '{"players":1}'; }
        new_game() {}
        load_game() {}
        configure_staging() {}
        close_staging() {}
        start_staging() { return ''; }
        take_save() { return undefined; }
        open_guest_seats() {}
        set_join_code(code?: string | null) { this.joinCode = code; }
        save_game() { return 'save'; }
        take_recordings() { return '[]'; }
        free() { this.freed = true; }
      },
    });
    if (wasmQueue.length > 0) {
      const gate = wasmQueue.shift()!;
      gate.resolve = finish;
    } else {
      finish();
    }
  }),
}));

vi.mock('../platform/archive', () => ({ recordGameHistory: vi.fn(async () => {}) }));
vi.mock('../platform/gameUpload', () => ({ uploadsGames: () => false }));

import { hostedJoinCode, hostedRoomId, hostingRecord, startHosting, stopHosting } from './hosting';

class StubWebSocket {
  binaryType = '';
  readyState = 1;
  onopen: ((ev: unknown) => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onclose: ((ev: unknown) => void) | null = null;
  onerror: ((ev: unknown) => void) | null = null;
  closed = false;
  send() {}
  close() { this.closed = true; this.readyState = 3; }
}

const announce = { name: 'Host', build: 'test', rules_version: 1, protocol: 1 };

describe('hosting lifecycle', () => {
  beforeEach(() => {
    createdEngines.length = 0;
    wasmQueue = [];
    const store = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => store.set(k, v),
      removeItem: (k: string) => store.delete(k),
    });
    vi.stubGlobal('WebSocket', StubWebSocket);
  });

  afterEach(() => {
    stopHosting();
    setOnlineApi();
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  });

  it('stops and rejects an earlier startHosting() when an overlapping call supersedes it during announce()', async () => {
    const resolves: Array<(room: string) => void> = [];
    vi.stubGlobal('fetch', vi.fn(() => new Promise((resolve) => {
      resolves.push((room: string) => resolve({
        ok: true,
        status: 200,
        headers: { get: () => null },
        json: async () => ({ room, host_key: `key-${room}` }),
        text: async () => JSON.stringify({ room, host_key: `key-${room}` }),
      }));
    })));

    const first = startHosting('https://relay.test', announce);
    await vi.waitFor(() => expect(resolves).toHaveLength(1));

    const second = startHosting('https://relay.test', announce);
    await vi.waitFor(() => expect(resolves).toHaveLength(2));

    // The earlier engine was stopped and freed as soon as the second call took over.
    expect(createdEngines[0].freed).toBe(true);

    // Resolving the superseded announcement must reject without clobbering the second host.
    resolves[0]('room-old');
    await expect(first).rejects.toThrow(/replaced/i);

    resolves[1]('room-new');
    const host = await second;
    expect(host.room?.room).toBe('room-new');
    expect(hostedRoomId()).toBe('room-new');
    expect(hostingRecord()?.room.room).toBe('room-new');
    expect(hostingHere()).toBe(true);
    expect(createdEngines[1].freed).toBe(false);
  });

  it('does not leak an engine or install a host when stopHosting() interrupts startHosting()', async () => {
    let resolveFetch!: () => void;
    vi.stubGlobal('fetch', vi.fn(() => new Promise((resolve) => {
      resolveFetch = () => resolve({
        ok: true,
        status: 200,
        headers: { get: () => null },
        json: async () => ({ room: 'room-aborted', host_key: 'k' }),
        text: async () => '',
      });
    })));

    const pending = startHosting('https://relay.test', announce);
    await vi.waitFor(() => expect(resolveFetch).toBeDefined());
    stopHosting();
    expect(createdEngines[0].freed).toBe(true);

    resolveFetch();
    await expect(pending).rejects.toThrow(/replaced/i);
    expect(hostedRoomId()).toBeNull();
    expect(hostingHere()).toBe(false);
  });

  it('aborts an earlier call superseded during WASM loading without constructing its engine', async () => {
    const gate = { resolve: () => {} };
    wasmQueue.push(gate);
    vi.stubGlobal('fetch', vi.fn(async () => ({
      ok: true,
      status: 200,
      headers: { get: () => null },
      json: async () => ({ room: 'room-winner', host_key: 'k' }),
      text: async () => '',
    })));

    const first = startHosting('https://relay.test', announce);
    const second = startHosting('https://relay.test', announce);
    const winner = await second;
    expect(winner.room?.room).toBe('room-winner');
    expect(createdEngines).toHaveLength(1);

    gate.resolve();
    await expect(first).rejects.toThrow(/replaced/i);
    expect(createdEngines).toHaveLength(1);
    expect(hostedRoomId()).toBe('room-winner');
  });

  it('coalesces two overlapping boot() resumes on a saved locked room with one live endpoint and intact session data', async () => {
    const gate = { resolve: () => {} };
    wasmQueue.push(gate);
    const lockedAnnounce = { ...announce, locked: true };
    const savedRecord = { relay: 'https://relay.test', announce: lockedAnnounce, room: { room: 'room-locked', host_key: 'secret-key' } };
    sessionStorage.setItem('legatum.online.hosting', JSON.stringify(savedRecord));
    sessionStorage.setItem('legatum.online.save', 'saved-locked-game');
    sessionStorage.setItem('legatum.online.joincode', 'WOLF42');

    let infoResolves: Array<() => void> = [];
    setOnlineApi({
      info: () => new Promise((resolve) => {
        infoResolves.push(() => resolve({ relay: 'https://relay.test', build: 'test', rules_version: 1, protocol: 1 }));
      }),
    });

    // Simulate React StrictMode double-mount calling boot() twice before either completes.
    const boot1 = useGame.getState().boot();
    const boot2 = useGame.getState().boot();
    await vi.waitFor(() => expect(infoResolves).toHaveLength(2));
    infoResolves[0]();
    infoResolves[1]();
    await Promise.resolve();
    await Promise.resolve();

    // Release the single coalesced WASM load.
    gate.resolve();
    await Promise.all([boot1, boot2]);

    // Exactly one live engine/endpoint exists and all session data remains intact.
    expect(createdEngines).toHaveLength(1);
    expect(createdEngines[0].freed).toBe(false);
    expect(createdEngines[0].joinCode).toBe('WOLF42');
    expect(hostingHere()).toBe(true);
    expect(hostedRoomId()).toBe('room-locked');
    expect(hostedJoinCode()).toBe('WOLF42');
    expect(hostingRecord()).toEqual(savedRecord);
    expect(sessionStorage.getItem('legatum.online.save')).toBe('saved-locked-game');
    expect(sessionStorage.getItem('legatum.online.joincode')).toBe('WOLF42');
    const status = await fetchStatus();
    expect(status?.is_local).toBe(true);
  });

  it('returns the already-running host when a duplicate resume arrives right after startup finishes', async () => {
    const lockedAnnounce = { ...announce, locked: true };
    const savedRecord = { relay: 'https://relay.test', announce: lockedAnnounce, room: { room: 'room-locked', host_key: 'secret-key' } };
    sessionStorage.setItem('legatum.online.hosting', JSON.stringify(savedRecord));
    sessionStorage.setItem('legatum.online.save', 'saved-locked-game');
    sessionStorage.setItem('legatum.online.joincode', 'WOLF42');

    const first = await startHosting('https://relay.test', lockedAnnounce, savedRecord);
    const second = await startHosting('https://relay.test', lockedAnnounce, savedRecord);

    expect(second).toBe(first);
    expect(createdEngines).toHaveLength(1);
    expect(createdEngines[0].freed).toBe(false);
    expect(hostingHere()).toBe(true);
    expect(hostedJoinCode()).toBe('WOLF42');
    expect(sessionStorage.getItem('legatum.online.save')).toBe('saved-locked-game');
  });
});
