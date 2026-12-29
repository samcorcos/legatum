// "One more turn" and "End the game for everyone" in an online game, through the real WASM host: only the host's own connection can continue a won
// game, and every connected seat gets its unfinished view at once, so guests resume without a click.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { RemoteClient } from '../remote';
import { FakeSocket } from '../test/fakeSocket';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));

interface Engine {
  new_game(setup: string): void;
  save_game(): string;
  open_guest_seats(): void;
  connect(local: boolean, now: number): number;
  receive(conn: number, text: string, now: number): void;
  drain(now: number): string;
  take_save(): string | undefined;
  free(): void;
}
type Msg = { type: string; [k: string]: unknown };

describe.skipIf(!available)('online One more turn (WASM)', () => {
  const load = async () => (await import('../wasm-pkg/legatum.js')) as unknown as {
    BrowserHost: new (save?: string | null) => Engine;
    Game: { standard_setup(...args: string[]): string };
  };

  it('the host continues a game its guest won; the guest cannot', async () => {
    const { BrowserHost, Game } = await load();
    const setup = JSON.parse(Game.standard_setup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
    setup.players = setup.players.map((p: { is_human?: boolean }, i: number) => ({ ...p, is_human: i < 2 }));
    const first = new BrowserHost(null);
    first.new_game(JSON.stringify(setup));
    // The guest's seat (player 1) has won.
    const save = JSON.parse(first.save_game());
    first.free();
    // Without its archive (the archive records the unfinished game and would not match).
    delete save.archive;
    save.finished = true;
    save.winner = save.players[1].team;
    const host = new BrowserHost(JSON.stringify(save));
    host.open_guest_seats();

    const inbox = new Map<number, Msg[]>();
    const pump = () => {
      for (const { conn, texts } of JSON.parse(host.drain(0)) as { conn: number; texts: string[] }[]) {
        inbox.set(conn, [...(inbox.get(conn) ?? []), ...texts.map((t) => JSON.parse(t) as Msg)]);
      }
    };
    const send = (conn: number, msg: object) => { host.receive(conn, JSON.stringify(msg), 0); pump(); };
    const take = (conn: number) => { const got = inbox.get(conn) ?? []; inbox.set(conn, []); return got; };
    const sit = (conn: number, seat: number) => {
      send(conn, { type: 'game_take', seat });
      const token = take(conn).find((m) => m.type === 'seat_token')!;
      send(conn, { type: 'join', seat, name: seat ? 'Bo' : 'Ada', token: token.token });
      return take(conn);
    };
    const h = host.connect(true, 0);
    const g = host.connect(false, 0);
    const joined = sit(h, 0);
    const gameId = joined.find((m) => m.type === 'welcome')!.game_id as string;
    expect((joined.find((m) => m.type === 'view')!.view as { finished: boolean }).finished).toBe(true);
    sit(g, 1);
    host.take_save();

    // What the host's RemoteClient puts on the wire.
    const wire = new FakeSocket('loopback');
    const client = new RemoteClient(0, 'Ada', 'ws://loopback', () => wire);
    Object.assign(client, { state: 'open', gameId, socket: wire });
    wire.readyState = 1;
    expect(client.continueGame()).toBe(true);
    const frame = wire.sent.at(-1)!;
    expect(frame).toEqual({ type: 'continue_after_victory', game_id: gameId });

    // A guest sending the same frame is refused and nothing changes.
    send(g, frame);
    expect(take(g).find((m) => m.type === 'error')?.message).toMatch(/Only the host/);
    expect(take(h).some((m) => m.type === 'view')).toBe(false);
    expect(host.take_save()).toBeUndefined();

    send(h, frame);
    for (const conn of [h, g]) {
      const view = take(conn).find((m) => m.type === 'view')!.view as { finished: boolean; continued_after_victory?: boolean; winner: number };
      expect(view.finished).toBe(false);
      expect(view.continued_after_victory).toBe(true);
      expect(view.winner).toBe(save.players[1].team);
    }
    expect(JSON.parse(host.take_save()!).continued_after_victory).toBe(true);
    host.free();
  });

  it('the host ends the game for everyone; the guest cannot', async () => {
    const { BrowserHost, Game } = await load();
    const setup = JSON.parse(Game.standard_setup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
    setup.players = setup.players.map((p: { is_human?: boolean }, i: number) => ({ ...p, is_human: i < 2 }));
    const host = new BrowserHost(null);
    host.new_game(JSON.stringify(setup));
    host.open_guest_seats();
    const inbox = new Map<number, Msg[]>();
    const pump = () => {
      for (const { conn, texts } of JSON.parse(host.drain(0)) as { conn: number; texts: string[] }[]) {
        inbox.set(conn, [...(inbox.get(conn) ?? []), ...texts.map((t) => JSON.parse(t) as Msg)]);
      }
    };
    const send = (conn: number, msg: object) => { host.receive(conn, JSON.stringify(msg), 0); pump(); };
    const take = (conn: number) => { const got = inbox.get(conn) ?? []; inbox.set(conn, []); return got; };
    const sit = (conn: number, seat: number) => {
      send(conn, { type: 'game_take', seat });
      const token = take(conn).find((m) => m.type === 'seat_token')!;
      send(conn, { type: 'join', seat, name: seat ? 'Bo' : 'Ada', token: token.token });
      return take(conn);
    };
    const h = host.connect(true, 0);
    const g = host.connect(false, 0);
    const gameId = sit(h, 0).find((m) => m.type === 'welcome')!.game_id as string;
    sit(g, 1);
    take(h);

    const wire = new FakeSocket('loopback');
    const client = new RemoteClient(0, 'Ada', 'ws://loopback', () => wire);
    Object.assign(client, { state: 'open', gameId, socket: wire });
    wire.readyState = 1;
    expect(client.endGame()).toBe(true);
    const frame = wire.sent.at(-1)!;
    expect(frame).toEqual({ type: 'end_game', game_id: gameId });

    send(g, frame);
    expect(take(g).find((m) => m.type === 'error')?.message).toMatch(/Only the host/);
    expect(take(h).some((m) => m.type === 'view')).toBe(false);

    send(h, frame);
    for (const conn of [h, g]) {
      const view = take(conn).find((m) => m.type === 'view')!.view as { finished: boolean; ended_early?: boolean; winner: number | null };
      expect(view).toMatchObject({ finished: true, ended_early: true });
      expect(view.winner ?? null).toBeNull();
    }
    host.free();
  });
});
