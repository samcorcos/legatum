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
});
