import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';
import { E2E_RELAY } from '../e2e/fixtures';
import { withFront } from '../e2e/limitedWarSave';
import { ChunkAssembler } from '../src/relaySocket';
import type { ServerMsg } from '../src/remote';
import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';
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

/**
 * A match in which Ada's army holds Alice's only city. Alice falls on the turn Ada imposes a Peace that keeps
 * it (`takeLastCity`), so nothing here waits for what an AI empire decides.
 */
function lastStand() {
  const newGame = new Game(JSON.stringify({
    seed: '1', width: 24, height: 16, turn_limit: null, barbarians: true, deals: true, industry: true,
    players: [
      { name: 'Ada', faction: 'Athens', team: 0, is_human: true },
      { name: 'Alice', faction: 'India', team: 1, is_human: true },
      { name: 'AI 3', faction: 'Sparta', team: 2, is_human: false, difficulty: 'Hard' },
      { name: 'AI 4', faction: 'Mongols', team: 3, is_human: false, difficulty: 'Hard' },
    ],
  }));
  let start: string, view: PlayerView;
  try { start = newGame.save(); view = JSON.parse(newGame.view(1)); } finally { newGame.free(); }
  const held = lawfulCities(view, 1).map(c => c.id);
  expect(held).toHaveLength(1);
  const game = Game.load(withFront(start, { me: 0, enemy: 1, held, since: 1, unitsLost: { mine: 0, theirs: 0 },
    edit: save => { delete (save as { archive?: unknown }).archive; } })); // The start's own record no longer matches.
  try {
    // Alice sends her units away, and a turn passes, so that Ada sees the land around the city.
    const orders = view.units.filter(u => u.owner === 1).map(u => ({ type: 'DisbandUnit', unit: u.id }));
    expect(JSON.parse(game.validate(1, JSON.stringify(orders)))).toEqual([]);
    game.end_turn(JSON.stringify({ 0: [], 1: orders }));
    return { game: game.save(), turn: game.turn() };
  } finally { game.free(); }
}

/** Ada orders the Peace that takes Alice's last city when the turn ends. */
export const takeLastCity = (host: Page, city: number) => host.evaluate(city => {
  const s = (window as unknown as { legatum: typeof useGame }).legatum.getState();
  s.editOrders(o => [...o, { type: 'ProposeSettlement', to: 1, cities: [city], impose: true }]);
}, city);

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
