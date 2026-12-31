import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';
import { E2E_RELAY } from '../e2e/fixtures';
import { ChunkAssembler } from '../src/relaySocket';
import type { ServerMsg } from '../src/remote';
import type { PlayerView, TurnResult } from '../src/types';
import { openRoom } from '../src/test/onlineGuest';
import { Game, initSync } from '../src/wasm-pkg/legatum.js';

type ViewPacket = Extract<ServerMsg, { type: 'view' }>;

/** Check the actual guest packets independently of what the guest store accepts. Only the test runner reads the host save. */
export async function guestConnection(guest: Page) {
  initSync({ module: readFileSync(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url)) });
  let down = false, cut = () => {};
  const views: ViewPacket[] = [];
  await guest.routeWebSocket('**/*', ws => {
    if (down || new URL(ws.url()).host !== new URL(E2E_RELAY).host) { void ws.close(); return; }
    const relay = ws.connectToServer(), chunks = new ChunkAssembler();
    relay.onMessage(data => {
      const text = chunks.push(data.toString());
      if (text) {
        const msg = JSON.parse(text) as ServerMsg;
        if (msg.type === 'view') views.push(msg);
      }
      ws.send(data);
    });
    cut = () => { void ws.close(); void relay.close(); };
  });
  return {
    disconnect() { down = true; cut(); },
    reconnect() { down = false; },
    async check(host: Page, perspective: 'playing' | 'god' | number) {
      const save = await host.evaluate(() => sessionStorage.getItem('legatum.online.save')!);
      const game = Game.load(save);
      try {
        const view: PlayerView = JSON.parse(perspective === 'god' ? game.observer_view_for(1)
          : game.view(perspective === 'playing' ? 1 : perspective));
        // A guest is sent less than it could see: not who the empires are that it has not met (core `view::guest`).
        const sent = perspective === 'playing' ? guestView(save) : view;
        const met = new Set([view.team, ...view.diplomacy.met]);
        if (perspective === 'playing') for (const p of sent.players) expect(!!p.unmet || met.has(p.team), `player ${p.id}`).toBe(true);
        const expected = { type: 'view', view: sent, ...(perspective === 'playing' ? {} : { observer: true }),
          ...(typeof perspective === 'number' ? { perspective } : {}) };
        expect(views.length, 'guest received a view').toBeGreaterThan(0);
        for (const packet of views.splice(0)) expect(packet).toEqual(expected);
        return view;
      } finally { game.free(); }
    },
  };
}

/** What a host of `save` sends the guest in seat 1. */
function guestView(save: string): PlayerView {
  const room = openRoom(save, 1, false);
  try { return room.first; } finally { room.free(); }
}

/** The cities `player` owns by law, whether or not an enemy army holds them. */
export const lawfulCities = (view: PlayerView, player: number) => view.cities.filter(c => (c.occupied_from ?? c.owner) === player);

/** Play one seeded match up to the turn the guest falls: its last city is occupied, and the occupier then imposes a Peace
 *  that takes it. The saved position is never edited. */
function lastStandOn(seed: number) {
  const game = new Game(JSON.stringify({
    seed: String(seed), width: 24, height: 16, turn_limit: null, barbarians: true, deals: true, industry: true,
    players: [
      { name: 'Ada', faction: 'Athens', team: 0, is_human: true },
      { name: 'Alice', faction: 'India', team: 1, is_human: true },
      { name: 'AI 3', faction: 'Sparta', team: 2, is_human: false, difficulty: 'Hard' },
      { name: 'AI 4', faction: 'Mongols', team: 3, is_human: false, difficulty: 'Hard' },
    ],
  }));
  try {
    const initial: PlayerView = JSON.parse(game.view(1));
    const orders = initial.units.filter(u => u.owner === 1).map(u => ({ type: 'DisbandUnit', unit: u.id }));
    expect(JSON.parse(game.validate(1, JSON.stringify(orders)))).toEqual([]);
    game.end_turn(JSON.stringify({ 0: [], 1: orders }));
    while (game.turn() < 60) {
      const turn = game.turn(), save = game.save(), lawful = lawfulCities(JSON.parse(game.view(1)), 1);
      const result: TurnResult = JSON.parse(game.end_turn('{"0":[],"1":[]}'));
      const { players }: PlayerView = JSON.parse(game.observer_view_for(1));
      // The test watches the other seats next, so they must still be playing.
      if (result.finished || players.some(p => p.id !== 1 && !p.alive)) return;
      if (!players[1].alive) {
        const told = result.events.some(e => e.type === 'PlayerEliminated' && e.player === 1);
        return told && lawful.length === 1 && lawful[0].owner !== 1 ? { game: save, turn } : undefined;
      }
    }
  } finally { game.free(); }
}

/** The first seed whose match reaches that position. One fixed seed stops working whenever the AI plays differently. */
function lastStand() {
  for (let seed = 1; seed <= 20; seed++) {
    const found = lastStandOn(seed);
    if (found) return found;
  }
  throw new Error('No seeded match took the guest\'s last city');
}

let position: ReturnType<typeof lastStand> | undefined;
export async function hostLastStand(host: Page, guest: Page) {
  position ??= lastStand();
  const file = { format: 'legatum-save', version: 1, client: 'wasm', names: ['Ada', 'Alice'], savedAt: new Date().toISOString(), ...position };
  await host.goto('/?client=wasm');
  await host.getByRole('button', { name: /^Multiplayer/ }).click();
  await host.getByLabel('Your name', { exact: true }).fill('Ada');
  const chooser = host.waitForEvent('filechooser');
  await host.getByRole('button', { name: /^Host a saved game/ }).click();
  await (await chooser).setFiles({ name: 'match.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)) });
  await expect(host.getByTestId('turn-number')).toHaveText(String(position.turn));
  const room = await host.evaluate(() => JSON.parse(sessionStorage.getItem('legatum.online.hosting')!).room.room);
  await guest.goto('/?client=wasm&join=' + encodeURIComponent(room));
  await guest.getByRole('button', { name: /Play as Alice/ }).click();
  await expect(guest.getByTestId('turn-number')).toHaveText(String(position.turn));
}
