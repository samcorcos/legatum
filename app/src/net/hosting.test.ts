import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fetchStatus, hostingHere } from '../remote';
import { setOnlineApi } from '../platform/online';
import { useGame } from '../store';
import type { HostEngine } from './browserHost';

const createdEngines: { freed: boolean; joinCode?: string | null }[] = [];
const createdTunnels: StubWebSocket[] = [];
let wasmQueue: Array<{ resolve: () => void }> = [];
let recordings: string[] = [];
const uploads = vi.hoisted(() => ({ on: false }));

vi.mock('../wasmClient', () => ({
  loadWasmModule: () => new Promise((resolve) => {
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
        take_recordings() { return JSON.stringify(recordings.splice(0)); }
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

const recordGameHistoryMock = vi.fn<(json: string) => Promise<void>>(async () => {});
vi.mock('../platform/archive', () => ({ recordGameHistory: (json: string) => recordGameHistoryMock(json) }));
vi.mock('../platform/gameUpload', () => ({
  uploadsGames: () => uploads.on,
  historyToRecord: (c: { archive(): string }, notes: unknown[]) => (uploads.on && notes.length ? JSON.stringify({ ...JSON.parse(c.archive()), live_feedback: notes }) : c.archive()),
}));

import { clearHostedFeedbackConsent, hostedFeedback, hostedGameId, hostNextGameWithFeedback, keepHostedFeedback, hostedJoinCode, hostedRoomId, hostingRecord, startHosting, stopHosting } from './hosting';

class StubWebSocket {
  binaryType = '';
  readyState = 1;
  onopen: ((ev: unknown) => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onclose: ((ev: unknown) => void) | null = null;
  onerror: ((ev: unknown) => void) | null = null;
  closed = false;
  constructor(public url: string) { createdTunnels.push(this); }
  send() {}
  close() { this.closed = true; this.readyState = 3; }
}

const announce = { name: 'Host', build: 'test', rules_version: 1, protocol: 1 };

describe('hosting lifecycle', () => {
  beforeEach(() => {
    createdEngines.length = 0;
    createdTunnels.length = 0;
    wasmQueue = [];
    recordings = [];
    uploads.on = false;
    recordGameHistoryMock.mockClear();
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

  describe('Live game feedback for the host (#3747)', () => {
    const note = (text: string) => ({ turn: 1, ts: '2026-12-28T00:00:00.000Z', text });
    const record = (id: string, turn: number) => JSON.stringify({ metadata: { game_id: id, turn_count: turn } });
    const filed = () => recordGameHistoryMock.mock.calls.map(([json]) => JSON.parse(json));
    const host = async () => {
      uploads.on = true;
      vi.stubGlobal('fetch', vi.fn(async () => ({
        ok: true, status: 200, headers: { get: () => null },
        json: async () => ({ room: 'r', host_key: 'k' }), text: async () => '',
      })));
      return startHosting('https://relay.test', announce);
    };

    it("files the notes with that game's records only, and starts the next game without them", async () => {
      const h = await host();
      hostNextGameWithFeedback(true);
      expect(hostedGameId()).toBeNull();
      recordings.push(record('web-a', 0));
      h.pump();
      expect(hostedGameId()).toBe('web-a');
      expect(hostedFeedback()).toMatchObject({ on: true, notes: [] });
      keepHostedFeedback(true, [note('one')]);
      recordings.push(record('web-a', 1), record('web-b', 0));
      h.pump();
      expect(filed().map((r) => [r.metadata.game_id, r.live_feedback?.length])).toEqual([['web-a', undefined], ['web-a', 1], ['web-b', undefined]]);
      expect(hostedFeedback()).toMatchObject({ on: false, notes: [] });
    });

    it('clears consent for both the open room and the next game without deleting notes', async () => {
      const h = await host();
      recordings.push(record('web-a', 1));
      h.pump();
      keepHostedFeedback(true, [note('before')]);
      hostNextGameWithFeedback(true);
      clearHostedFeedbackConsent();
      expect(hostedFeedback()).toMatchObject({ on: false, consented: false, notes: [note('before')] });
      recordings.push(record('web-b', 0));
      h.pump();
      expect(hostedFeedback()).toMatchObject({ on: false, consented: false, notes: [] });
    });

    it('never carries the choice made for a game that did not start over to another game', async () => {
      await host();
      hostNextGameWithFeedback(true);
      stopHosting();
      const other = await host();
      recordings.push(record('web-b', 0));
      other.pump();
      expect(hostedFeedback()).toMatchObject({ on: false, notes: [] });
      // The same when another room replaces this one without closing it first.
      hostNextGameWithFeedback(true);
      const replaced = await host();
      recordings.push(record('web-c', 0));
      replaced.pump();
      expect(hostedFeedback()).toMatchObject({ on: false, notes: [] });
    });

    it('files notes made since the last record when the host ends the game, once, then forgets them', async () => {
      const h = await host();
      recordings.push(record('web-a', 5));
      h.pump();
      keepHostedFeedback(true, [note('late')]);
      stopHosting();
      stopHosting();
      expect(hostedGameId()).toBeNull();
      expect(filed()).toHaveLength(2);
      expect(filed()[1]).toMatchObject({ metadata: { game_id: 'web-a', turn_count: 5 }, live_feedback: [note('late')] });
      expect(hostedFeedback()).toMatchObject({ on: false, notes: [] });
      expect(sessionStorage.getItem('legatum.online.feedback')).toBeNull();
    });

    it("keeps the notes over a reload, so the resumed game's first record still has them", async () => {
      sessionStorage.setItem('legatum.online.save', 'saved');
      sessionStorage.setItem('legatum.online.feedback', JSON.stringify({ game: 'web-a', on: true, notes: [note('before')] }));
      uploads.on = true;
      recordings.push(record('web-a', 5));
      const h = await startHosting('https://relay.test', announce, { relay: 'https://relay.test', announce, room: { room: 'r', host_key: 'k' } });
      h.pump();
      expect(hostedFeedback()).toMatchObject({ on: true, consented: false, notes: [note('before')] });
      expect(filed()[0].live_feedback).toEqual([note('before')]);
    });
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

  it('retires the old host before stop() so a tunnel closed listener cannot spawn a competing start during replacement', async () => {
    let fetchCount = 0;
    vi.stubGlobal('fetch', vi.fn(async () => {
      const n = ++fetchCount;
      return {
        ok: true,
        status: 200,
        headers: { get: () => null },
        json: async () => ({ room: `room-${n}`, host_key: `key-${n}` }),
        text: async () => JSON.stringify({ room: `room-${n}`, host_key: `key-${n}` }),
      };
    }));

    let reentrant: Promise<unknown> | undefined;
    const first = await startHosting('https://relay.test', announce, null, {
      tunnel: (state) => {
        if (state === 'closed') reentrant = startHosting('https://relay.test', announce);
      },
    });
    expect(first.room?.room).toBe('room-1');

    const second = await startHosting('https://relay.test', announce);
    expect(reentrant).toBeUndefined();
    expect(second.room?.room).toBe('room-2');
    expect(createdEngines.filter((e) => !e.freed)).toHaveLength(1);
    expect(createdTunnels.filter((t) => !t.closed)).toHaveLength(1);
    expect(hostedRoomId()).toBe('room-2');
    expect(hostingRecord()?.room.room).toBe('room-2');
    expect(hostingHere()).toBe(true);
    expect((await fetchStatus())?.is_local).toBe(true);
  });

  it('prevents engine/tunnel leaks when a close listener during replacement calls startHosting() and starts resolve out of order', async () => {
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

    // Start host 1 and attach a synchronous close hook on its tunnel that calls startHosting().
    const firstP = startHosting('https://relay.test', announce);
    await vi.waitFor(() => expect(resolves).toHaveLength(1));
    resolves[0]('room-1');
    await firstP;

    let syncReentrant: Promise<Awaited<typeof firstP>> | undefined;
    const origClose = createdTunnels[0].close.bind(createdTunnels[0]);
    createdTunnels[0].close = () => {
      origClose();
      syncReentrant = startHosting('https://relay.test', announce);
    };

    // Replace host 1: prevHost.stop() synchronously triggers the close hook which calls startHosting().
    // Because the old owner was retired with a monotonic generation before stop(), secondP rejects
    // immediately without clobbering syncReentrant.
    const secondP = startHosting('https://relay.test', announce);
    expect(syncReentrant).toBeDefined();
    await expect(secondP).rejects.toThrow(/replaced/i);

    // Wait for the re-entrant start's announce, then supersede it with another start and resolve OUT OF ORDER.
    await vi.waitFor(() => expect(resolves).toHaveLength(2));
    const finalP = startHosting('https://relay.test', announce);
    await vi.waitFor(() => expect(resolves).toHaveLength(3));

    // Resolve the winner first and the superseded start second (out of order).
    resolves[2]('room-final');
    const winner = await finalP;
    resolves[1]('room-reentrant');
    await expect(syncReentrant!).rejects.toThrow(/replaced/i);

    // Exactly one live engine, one live tunnel, one live local endpoint, and matching session record survive.
    expect(winner.room?.room).toBe('room-final');
    expect(createdEngines.filter((e) => !e.freed)).toHaveLength(1);
    expect(createdTunnels.filter((t) => !t.closed)).toHaveLength(1);
    expect(createdTunnels.find((t) => !t.closed)?.url).toContain('/rooms/room-final/');
    expect(hostedRoomId()).toBe('room-final');
    expect(hostingRecord()?.room.room).toBe('room-final');
    expect(hostingHere()).toBe(true);
    expect((await fetchStatus())?.is_local).toBe(true);
  });

  it('prevents leaks when direct host.stop() fires tunnel closed -> startHosting() and races out of order', async () => {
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

    let restartFromClosed: Promise<Awaited<ReturnType<typeof startHosting>>> | undefined;
    const firstP = startHosting('https://relay.test', announce, null, {
      tunnel: (state) => {
        if (state === 'closed') restartFromClosed = startHosting('https://relay.test', announce);
      },
    });
    await vi.waitFor(() => expect(resolves).toHaveLength(1));
    resolves[0]('room-1');
    const first = await firstP;

    // Directly stopping the running host triggers its closed tunnel listener -> startHosting().
    first.stop();
    expect(restartFromClosed).toBeDefined();
    await vi.waitFor(() => expect(resolves).toHaveLength(2));

    // A newer startHosting() supersedes it and resolves first; the earlier restart resolves last.
    const newerP = startHosting('https://relay.test', announce);
    await vi.waitFor(() => expect(resolves).toHaveLength(3));
    resolves[2]('room-winner');
    const winner = await newerP;
    resolves[1]('room-stale');
    await expect(restartFromClosed!).rejects.toThrow(/replaced/i);

    expect(winner.room?.room).toBe('room-winner');
    expect(createdEngines.filter((e) => !e.freed)).toHaveLength(1);
    expect(createdTunnels.filter((t) => !t.closed)).toHaveLength(1);
    expect(createdTunnels.find((t) => !t.closed)?.url).toContain('/rooms/room-winner/');
    expect(hostedRoomId()).toBe('room-winner');
    expect(hostingRecord()?.room.room).toBe('room-winner');
    expect(hostingHere()).toBe(true);
    expect((await fetchStatus())?.is_local).toBe(true);
  });

  it('rejects corrupted, partial, or polluted sessionStorage records in hostingRecord() and hostedJoinCode()', () => {
    const corruptEntries = [
      'not-json',
      'null',
      '[]',
      JSON.stringify({ relay: 'https://relay.test', room: { room: 'r1', host_key: 'k1' } }), // missing announce
      JSON.stringify({ relay: 'https://relay.test', announce: null, room: { room: 'r1', host_key: 'k1' } }),
      JSON.stringify({ relay: 'https://relay.test', announce: { name: '', build: 'b', rules_version: '1', protocol: 1 }, room: { room: 'r1', host_key: 'k1' } }),
      JSON.stringify({ relay: '', announce, room: { room: 'r1', host_key: 'k1' } }),
      JSON.stringify({ relay: 'https://relay.test', announce, room: { room: '', host_key: 'k1' } }),
      JSON.stringify({ relay: 'https://relay.test', announce, room: { room: 'r1', host_key: '' } }),
    ];
    for (const raw of corruptEntries) {
      sessionStorage.setItem('legatum.online.hosting', raw);
      expect(hostingRecord(), raw).toBeNull();
      expect(() => hostedJoinCode(), raw).not.toThrow();
      expect(hostedJoinCode(), raw).toBeNull();
    }

    // Valid record with extra polluted keys is sanitized cleanly, and empty join code normalizes to null.
    sessionStorage.setItem(
      'legatum.online.hosting',
      '{"relay":"https://relay.test","announce":{"name":"Host","build":"b","rules_version":1,"protocol":1,"locked":true,"evil":1},"room":{"room":"r1","host_key":"k1","extra":2},"__proto__":{"polluted":true}}',
    );
    sessionStorage.setItem('legatum.online.joincode', '');
    const rec = hostingRecord();
    expect(rec).toEqual({
      relay: 'https://relay.test',
      announce: { name: 'Host', build: 'b', rules_version: 1, protocol: 1, locked: true },
      room: { room: 'r1', host_key: 'k1' },
    });
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
    expect(hostedJoinCode()).toBeNull();
  });

  it('frees the WASM engine and resets hosting state when set_join_code() throws during startHosting()', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => ({
      ok: true,
      status: 200,
      headers: { get: () => null },
      json: async () => ({ room: 'room-ok', host_key: 'k' }),
      text: async () => '',
    })));

    // Simulate engine rejecting an invalid join code via a custom resume with locked=true and bad code.
    const lockedAnnounce = { ...announce, locked: true };
    const savedRecord = { relay: 'https://relay.test', announce: lockedAnnounce, room: { room: 'room-bad', host_key: 'k' } };
    sessionStorage.setItem('legatum.online.hosting', JSON.stringify(savedRecord));
    sessionStorage.setItem('legatum.online.joincode', 'BAD!');

    const origPush = createdEngines.push.bind(createdEngines);
    let rejectNextCode = true;
    vi.spyOn(createdEngines, 'push').mockImplementation((eng) => {
      if (rejectNextCode) {
        rejectNextCode = false;
        (eng as unknown as HostEngine).set_join_code = () => { throw new Error('Invalid join code'); };
      }
      return origPush(eng);
    });

    await expect(startHosting('https://relay.test', lockedAnnounce, savedRecord)).rejects.toThrow('Invalid join code');
    // The constructed WASM engine must have been freed.
    expect(createdEngines[0].freed).toBe(true);

    // Retrying the same resume after fixing the join code must NOT return the cached rejected promise!
    sessionStorage.setItem('legatum.online.joincode', 'WOLF42');
    const recovered = await startHosting('https://relay.test', lockedAnnounce, savedRecord);
    expect(recovered.room?.room).toBe('room-bad');
    expect(createdEngines[1].freed).toBe(false);
    expect(createdEngines[1].joinCode).toBe('WOLF42');
  });

  it('suppresses stale onRecording error callbacks after stopHosting()', async () => {
    let rejectRecording!: (err: Error) => void;
    recordGameHistoryMock.mockImplementationOnce(() => new Promise((_res, rej) => { rejectRecording = rej; }));
    vi.stubGlobal('fetch', vi.fn(async () => ({
      ok: true,
      status: 200,
      headers: { get: () => null },
      json: async () => ({ room: 'room-rec', host_key: 'k' }),
      text: async () => '',
    })));

    const onError = vi.fn();
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    try {
      const host = await startHosting('https://relay.test', announce, null, { error: onError });
      // Inject a recording into the live engine and pump it, then stop hosting before archive write rejects.
      (createdEngines[0] as unknown as HostEngine).take_recordings = () => JSON.stringify(['{"metadata":{"game_id":"web-a"}}']);
      host.pump();
      expect(rejectRecording).toBeDefined();
      stopHosting();
      rejectRecording(new Error('disk full'));
      await Promise.resolve();
      await Promise.resolve();
      expect(onError).not.toHaveBeenCalled();
    } finally {
      warnSpy.mockRestore();
      recordGameHistoryMock.mockReset();
      recordGameHistoryMock.mockImplementation(async () => {});
    }
  });

  it('refuses locked-room resume when the saved join code is whitespace-only without connecting', async () => {
    const lockedAnnounce = { ...announce, locked: true };
    const savedRecord = { relay: 'https://relay.test', announce: lockedAnnounce, room: { room: 'room-locked', host_key: 'k' } };
    sessionStorage.setItem('legatum.online.hosting', JSON.stringify(savedRecord));
    sessionStorage.setItem('legatum.online.joincode', '    ');

    expect(hostedJoinCode()).toBeNull();
    await expect(startHosting('https://relay.test', lockedAnnounce, savedRecord)).rejects.toThrow(/join code/i);
    expect(createdTunnels).toHaveLength(0);
    expect(createdEngines[0].freed).toBe(true);
  });
});
