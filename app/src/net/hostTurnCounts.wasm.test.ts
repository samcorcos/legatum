// The online host's turn counts, from the store through the real host engine into the game's record.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { onlineSaveFile, useGame } from '../store';
import type { PlayerView } from '../types';
import { hostedGameSave } from './hosting';

vi.mock('../platform/archive', () => ({ recordGameHistory: vi.fn(async () => {}), abandonGameHistory: vi.fn(async () => {}) }));

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));

describe.skipIf(!available)('host turn counts (WASM)', () => {
  afterEach(() => {
    useGame.getState().leaveOnline();
    vi.unstubAllGlobals();
  });

  it('adds a row a turn for the host, partial until the first whole turn', async () => {
    const { BrowserHost, Game } = (await import('../wasm-pkg/legatum.js')) as unknown as {
      BrowserHost: new () => { new_game(setup: string): void; save_game(): string; free(): void };
      Game: { standard_setup(...args: string[]): string };
    };
    const setup = JSON.parse(Game.standard_setup('42', 'India', 'Byzantium', 'Ada', 'Rome'));
    setup.players = setup.players.map((p: object, i: number) => ({ ...p, is_human: i === 0 }));
    const made = new BrowserHost();
    made.new_game(JSON.stringify(setup));
    const game = made.save_game();
    made.free();

    const kept = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => kept.set(k, v), removeItem: (k: string) => kept.delete(k),
    });
    vi.stubGlobal('WebSocket', class { readyState = 0; close() {} send() {} });
    vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, status: 200, headers: { get: () => null }, json: async () => ({ room: 'room', host_key: 'key' }), text: async () => '{}' })));
    useGame.setState({ online: { relay: 'https://relay.test', build: 'test', rules_version: 1, protocol: 1 } });
    const s = () => useGame.getState();
    expect(await s().hostOnlineFromSave('Ada', onlineSaveFile(game, [{ turn: 1, players: [] } as unknown as PlayerView]))).toBeNull();
    const reach = (turn: number) => vi.waitFor(() => expect(s().views?.[0]?.turn).toBe(turn), { timeout: 20_000 });
    await reach(1);
    await s().toggleReady();
    await reach(2);
    s().editOrders((orders) => [...orders, { type: 'SetResearch', tech: 'Irrigation' }]);
    s().editOrders((orders) => [...orders, { type: 'SkipUnit', unit: 99_999 }]);
    await vi.waitFor(() => expect(s().errors[0]).toHaveLength(1));
    s().editOrders((orders) => orders.slice(0, 1));
    await vi.waitFor(() => expect(s().errors[0]).toHaveLength(0));
    await s().toggleReady();
    await reach(3);

    const rows = JSON.parse(hostedGameSave()!).archive.turn_times;
    expect(rows).toHaveLength(2);
    expect(rows[0]).toMatchObject({ turn: 1, workload: { partial: true } });
    expect(rows[1]).toMatchObject({ turn: 2, era: 1, workload: { order_edits: 3, invalid_edits: 1, cancellations: 1, cities: 1, decisions: { research: 1, attacks: 0 } } });
    expect(rows[1].workload.partial).toBeUndefined();
  }, 60_000);

  it('captures guest workload in the store, overwrites on un-ready/re-ready, and records it in guest_workloads', async () => {
    const { BrowserHost, Game } = (await import('../wasm-pkg/legatum.js')) as unknown as {
      BrowserHost: new () => {
        new_game(setup: string): void;
        connect(local: boolean, now: number): number;
        receive(conn: number, text: string, now: number): void;
        drain(now: number): string;
        save_game(): string;
        free(): void;
      };
      Game: { standard_setup(...args: string[]): string };
    };
    const setup = JSON.parse(Game.standard_setup('42', 'India', 'Byzantium', 'Ada', 'Ben'));
    setup.players = setup.players.map((p: object, i: number) => ({ ...p, is_human: i < 2 }));
    const host = new BrowserHost();
    try {
      host.new_game(JSON.stringify(setup));
      let clock = 1000;
      const drain = () => JSON.parse(host.drain(clock += 10)) as { conn: number; texts: string[]; close: boolean }[];
      const hostConn = host.connect(true, clock);
      host.receive(hostConn, JSON.stringify({ type: 'game_take', seat: 0 }), clock);
      const hostToken = (drain().flatMap((d) => d.texts.map((t) => JSON.parse(t))).find((m) => m.type === 'seat_token') as { token: string; game_id: string });
      host.receive(hostConn, JSON.stringify({ type: 'join', seat: 0, name: 'Ada', token: hostToken.token }), clock);
      drain();

      const guestConn = host.connect(false, clock);
      // Connect the store as a guest over a fake WebSocket wired directly to BrowserHost's guest connection.
      const sockets: { onopen: ((ev: unknown) => void) | null; onmessage: ((ev: { data: string }) => void) | null; onclose: ((ev: unknown) => void) | null; onerror: ((ev: unknown) => void) | null; readyState: number; send(data: string): void; close(): void }[] = [];
      const flushHost = () => {
        for (const out of drain()) {
          if (out.conn === guestConn) {
            const sock = sockets.at(-1);
            for (const text of out.texts) sock?.onmessage?.({ data: text });
          }
        }
      };
      const kept = new Map<string, string>();
      vi.stubGlobal('sessionStorage', {
        getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => kept.set(k, v), removeItem: (k: string) => kept.delete(k),
      });
      vi.stubGlobal('WebSocket', class {
        readyState = 1;
        onopen: ((ev: unknown) => void) | null = null;
        onmessage: ((ev: { data: string }) => void) | null = null;
        onclose: ((ev: unknown) => void) | null = null;
        onerror: ((ev: unknown) => void) | null = null;
        constructor() {
          sockets.push(this);
          queueMicrotask(() => this.onopen?.({}));
        }
        send(data: string) {
          host.receive(guestConn, data, clock += 10);
          flushHost();
        }
        close() { this.readyState = 3; }
      });
      const statusJson = () => JSON.stringify({
        mode: 'server', has_game: true, turn: 1, is_local: false,
        seats: [
          { seat: 0, player: 0, name: 'Ada', faction: 'India', connected: true, reserved: true, ready: false, orders: 0 },
          { seat: 1, player: 1, name: 'Ben', faction: 'Byzantium', connected: false, reserved: false, ready: false, orders: 0 },
        ],
      });
      vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, status: 200, text: async () => statusJson() })));

      const s = () => useGame.getState();
      expect(await s().joinOnline('https://relay.test', 'r1')).toBeNull();
      s().joinSeat(1, 'Ben');
      const reach = (turn: number) => vi.waitFor(() => expect(s().views?.[0]?.turn).toBe(turn), { timeout: 20_000 });
      await reach(1);

      // Turn 1 (partial after initial join): guest readies, then host readies.
      await s().toggleReady();
      host.receive(hostConn, JSON.stringify({ type: 'ready', game_id: hostToken.game_id, turn: 1, ready: true }), clock += 10);
      flushHost();
      await reach(2);

      // Turn 2 (complete): guest edits orders, readies, un-readies, edits again, and re-readies (must overwrite without double-counting).
      s().editOrders((orders) => [...orders, { type: 'SetResearch', tech: 'Irrigation' }]);
      await vi.waitFor(() => expect(s().errors[0]).toHaveLength(0));
      await s().toggleReady();
      expect(s().ready[0]).toBe(true);
      await s().toggleReady(); // un-ready
      expect(s().ready[0]).toBe(false);
      s().editOrders((orders) => [...orders, { type: 'SetResearch', tech: 'Masonry' }]);
      await vi.waitFor(() => expect(s().errors[0]).toHaveLength(0));
      await s().toggleReady(); // re-ready
      expect(s().ready[0]).toBe(true);
      host.receive(hostConn, JSON.stringify({ type: 'ready', game_id: hostToken.game_id, turn: 2, ready: true }), clock += 10);
      flushHost();
      await reach(3);

      const guestWorkloads = JSON.parse(host.save_game()).archive.guest_workloads;
      expect(guestWorkloads).toHaveLength(2);
      expect(guestWorkloads[0]).toMatchObject({ turn: 1, player: 1, era: 1, workload: { partial: true } });
      expect(guestWorkloads[1]).toMatchObject({
        turn: 2,
        player: 1,
        era: 1,
        workload: { order_edits: 2, cities: 1, decisions: { research: 2, attacks: 0 } },
      });
      expect(guestWorkloads[1].workload.partial).toBeUndefined();
    } finally {
      host.free();
    }
  }, 60_000);
});
