// Parity of the shared Rust client logic (`crates/client`, through `Game.client_call`) with the TypeScript it will
// replace: reach, route previews, tap intents, units needing orders, the next unit, the decisions (offers to answer
// included), the race and who is not met yet, on real saves,
// for every unit of every living empire and every tile in its range.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { WasmClient } from './wasmClient';
import { reachTiles } from './map/reach';
import { planTurns, previewRoute } from './path';
import { pointerIntent } from './map/intent';
import { nextUnitNeedingOrders, unitsNeedingOrders } from './orders';
import { pendingDecisions } from './turnFlow';
import { spotsIn } from './airWing';
import { campaignsOf, phaseLabel } from './campaigns';
import { incomingOffers } from './diplomacy';
import { unmetTeam } from './empires';
import { buildTracks } from './vp';
import { distance, hexAt, tileIndex } from './hex';
import type { Hex, Order, PlayerView, UnitView } from './types';

const pkg = new URL('./wasm-pkg/legatum.js', import.meta.url);
const available = existsSync(fileURLToPath(pkg));
type GameStatics = { client_call(view: string, request: string): string };
let Game: GameStatics;
let client: WasmClient;

const savesDir = new URL('../../crates/wasm/tests/fixtures/saves/', import.meta.url);
const e2eSaves = new URL('../e2e/saves/', import.meta.url);
/** Every current-rules fixture save: plain envelopes and gzipped ones. */
function saves(): { name: string; text: string }[] {
  const plain = readdirSync(fileURLToPath(savesDir)).filter((f) => f.endsWith('.current.legatum'))
    .map((name) => ({ name, text: readFileSync(fileURLToPath(new URL(name, savesDir)), 'utf8') }));
  const zipped = ['p892-race-panel-t203.current.legatum.gz', 'sidebar-mid-t117.current.legatum.gz']
    .filter((name) => existsSync(fileURLToPath(new URL(name, e2eSaves))))
    .map((name) => ({ name, text: gunzipSync(readFileSync(fileURLToPath(new URL(name, e2eSaves)))).toString('utf8') }));
  return [...plain, ...zipped];
}

const call = <T>(view: PlayerView, request: object): T => JSON.parse(Game.client_call(JSON.stringify(view), JSON.stringify(request))) as T;
const key = (h: Hex) => `${h.q},${h.r}`;
/** Egypt's Chariot Archer: the TS reach prices terrain without its rule (crates/client/src/reach.rs). */
const chariot = (view: PlayerView, u: UnitView) => u.kind === 'Archer' && view.players.find((p) => p.id === u.owner)?.faction === 'Egypt';

/** The views to compare: every living empire's. */
function views(text: string): PlayerView[] {
  const envelope = JSON.parse(text) as { game: string };
  client.load(envelope.game);
  const first = client.view(0);
  return first.players.filter((p) => p.alive && p.id < 64).map((p) => (p.id === 0 ? first : client.view(p.id)));
}

/** Tiles within `radius` of `at` that are on the map. */
function around(view: PlayerView, at: Hex, radius: number): Hex[] {
  const out: Hex[] = [];
  view.tiles.forEach((_, i) => {
    const h = hexAt(i, view.width);
    if (distance(h, at) <= radius && tileIndex(h, view.width, view.height) === i) out.push(h);
  });
  return out;
}

type RustRoute = { path: Hex[] | null; steps: { hex: Hex; turn: number; ends_turn: boolean }[]; attack: boolean; risk: { hex: Hex; unit: number; stays: boolean; detour?: boolean; reserved?: boolean; persistent?: boolean; destination?: boolean } | null; crossed: Hex[] };

describe.skipIf(!available)('the Rust client agrees with the TypeScript on real saves', () => {
  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    Game = mod.Game as GameStatics;
    client = new WasmClient(mod.Game);
  });

  const list = available ? saves() : [];
  it('has fixture saves to compare', () => { expect(list.length).toBeGreaterThanOrEqual(6); });

  for (const save of list) {
    it(`${save.name}: reach, routes, intents and decisions match`, () => {
      let units = 0;
      let routes = 0;
      for (const view of views(save.text)) {
        const own = view.units.filter((u) => u.owner === view.me);
        // Reach.
        const reach = call<Record<string, number[]>>(view, { m: 'reach_all' });
        for (const u of own) {
          if (chariot(view, u)) continue;
          expect(reach[u.id], `reach of ${u.kind} #${u.id} (player ${view.me})`).toEqual([...reachTiles(view, u)].sort((a, b) => a - b));
        }
        // Routes to every tile in range: reach plus a ring beyond it.
        const moves: [number, Hex][] = own.flatMap((u) => around(view, u.pos, Math.min(u.max_moves + 2, 6)).map((h): [number, Hex] => [u.id, h]));
        const rust = call<RustRoute[]>(view, { m: 'routes', moves });
        moves.forEach(([id, to], i) => {
          const u = own.find((x) => x.id === id)!;
          const ts = previewRoute(view, u.pos, to, [], u.id);
          const label = `route of ${u.kind} #${u.id} (player ${view.me}) from ${key(u.pos)} to ${key(to)}`;
          const r = rust[i];
          expect(r.path, label).toEqual(ts.path);
          expect(r.risk, label).toEqual(ts.risk ? { hex: ts.risk.hex, unit: ts.risk.unit.id, stays: ts.risk.stays,
            ...(ts.risk.detour ? { detour: true } : {}), ...(ts.risk.reserved ? { reserved: true } : {}),
            ...(ts.risk.persistent ? { persistent: true } : {}), ...(ts.risk.destination ? { destination: true } : {}) } : null);
          expect(r.crossed, label).toEqual(ts.crossed ?? []);
          if (ts.path) {
            const crossed = new Set((ts.crossed ?? []).map(key));
            const steps = planTurns(view, ts.path, u.pos, u.max_moves, (h) => crossed.has(key(h)), u);
            expect(r.steps.map((s) => ({ hex: s.hex, turn: s.turn, endsTurn: s.ends_turn })), label).toEqual(steps);
          }
          routes++;
        });
        // Routes again with a plan: every other unit moving (by goto or a confirmed path), so friends that move out,
        // reserved first steps and confirmed routes are all in play.
        const orders: Order[] = own.flatMap((u, i): Order[] => {
          const far = Math.max(-1, ...(reach[u.id] ?? []));
          if (far < 0 || i % 3 === 2) return [];
          const to = hexAt(far, view.width);
          if (i % 3 === 0) return [{ type: 'MoveUnit', unit: u.id, to }];
          const path = previewRoute(view, u.pos, to, [], u.id).path;
          return path ? [{ type: 'MoveUnitPath', unit: u.id, to, path }] : [];
        });
        const planned: [number, Hex][] = own.flatMap((u) => (reach[u.id] ?? []).map((i): [number, Hex] => [u.id, hexAt(i, view.width)]));
        const withPlan = call<RustRoute[]>(view, { m: 'routes', orders, moves: planned });
        planned.forEach(([id, to], i) => {
          const u = own.find((x) => x.id === id)!;
          const ts = previewRoute(view, u.pos, to, orders, u.id);
          const label = `planned route of ${u.kind} #${u.id} (player ${view.me}) to ${key(to)}`;
          expect(withPlan[i].path, label).toEqual(ts.path);
          expect(withPlan[i].risk?.unit ?? null, label).toEqual(ts.risk?.unit.id ?? null);
          expect(withPlan[i].risk?.reserved ?? false, label).toEqual(ts.risk?.reserved ?? false);
          routes++;
        });
        expect(call<number[]>(view, { m: 'units_needing_orders', orders })).toEqual(unitsNeedingOrders(view, orders).map((u) => u.id));
        // Intents: with nothing selected, then with each own unit, over its range.
        for (const selected of [null, ...own]) {
          const tiles = selected ? around(view, selected.pos, 3) : own.slice(0, 3).flatMap((u) => around(view, u.pos, 2));
          for (const mode of ['normal', 'move', 'ranged'] as const) {
            const rustIntents = call<string[]>(view, { m: 'intents', selected: selected?.id ?? null, mode, tiles });
            expect(rustIntents, `intents with ${selected ? `#${selected.id}` : 'nothing'} selected, ${mode}`)
              .toEqual(tiles.map((h) => pointerIntent(view, selected, h, mode)));
          }
        }
        // Units needing orders, the sweep, and the 2a decisions.
        expect(call<number[]>(view, { m: 'units_needing_orders', orders: [] })).toEqual(unitsNeedingOrders(view, []).map((u) => u.id));
        const noAir = !(view.aircraft ?? []).some((a) => a.owner === view.me);
        if (noAir) {
          for (const current of [null, ...own.map((u) => u.id)]) {
            expect(call<number | null>(view, { m: 'next_unit', orders: [], current }), `next after ${current}`)
              .toEqual(nextUnitNeedingOrders(view, [], current)?.id ?? null);
          }
        }
        const rustDecisions = call<{ kind: string; id?: number }[]>(view, { m: 'pending_decisions', orders: [] });
        const tsDecisions = pendingDecisions(view, []).filter((d) => d.kind === 'unit' || d.kind === 'city' || d.kind === 'research');
        expect(rustDecisions.filter((d) => d.kind === 'unit').map((d) => d.id)).toEqual(tsDecisions.filter((d) => d.kind === 'unit' && !d.released).map((d) => 'id' in d && d.id));
        expect(rustDecisions.some((d) => d.kind === 'research')).toBe(tsDecisions.some((d) => d.kind === 'research'));
        // Air targets around each own city (the air wing's target list), and the campaigns.
        type RustSpot = { at: Hex; name: string; owner: number; city: boolean; camp: boolean; surprise: boolean };
        const ranges = [3, 8];
        const spots = call<{ city: number; range: number; hostile: RustSpot[]; peaceful: RustSpot[] }[]>(view, { m: 'air_spots', orders: [], ranges });
        const strip = (s: { at: Hex; name: string; owner: number; city: boolean }) => ({ at: s.at, name: s.name, owner: s.owner, city: s.city });
        spots.forEach((r) => {
          const city = view.cities.find((c) => c.id === r.city)!;
          const ts = spotsIn(view, city, r.range, []);
          const label = `air targets within ${r.range} of ${city.name} (player ${view.me})`;
          expect(r.hostile.map(strip), label).toEqual(ts.hostile.map(strip));
          expect(r.peaceful.map(strip), label).toEqual(ts.peaceful.map(strip));
        });
        expect(spots.length).toBe(view.cities.filter((c) => c.owner === view.me).length * ranges.length);
        expect(call<{ city: number; members: number[]; label: string }[]>(view, { m: 'campaigns', orders: [] }))
          .toEqual(campaignsOf(view, []).map((c) => ({ city: c.city, members: c.members.map((u) => u.id), label: phaseLabel(c) })));
        // Offers and calls to answer, by id: with nothing queued, and with a War on each offer's sender queued
        // (it settles the offer: playtest 8.9.2).
        const diplomacyIds = (ds: { kind: string; id?: number }[]) => ds.filter((d) => d.kind === 'diplomacy').map((d) => d.id);
        expect(diplomacyIds(rustDecisions)).toEqual(diplomacyIds(pendingDecisions(view, []) as { kind: string; id?: number }[]));
        for (const p of incomingOffers(view)) {
          const war: Order[] = [{ type: 'DeclareWar', against: p.from === view.team ? p.to : p.from, breach: false }];
          expect(diplomacyIds(call(view, { m: 'pending_decisions', orders: war })), `offer ${p.id} with War on its sender`)
            .toEqual(diplomacyIds(pendingDecisions(view, war) as { kind: string; id?: number }[]));
        }
        // The race: the same teams in the same order and ranks, and the same empires hidden as not met.
        if (!view.players.some((p) => p.score?.length)) {
          const race = call<{ team: number; rank: number; unmet: boolean }[]>(view, { m: 'race' });
          const tracks = buildTracks(view, { aliveOnly: true });
          expect(race.map((r) => [r.team, r.rank]), 'race order').toEqual(tracks.map((t) => [t.team, t.rank]));
          expect(race.map((r) => r.unmet), 'unmet empires').toEqual(tracks.map((t) => unmetTeam(view, t.team)));
        }
        units += own.length;
      }
      expect(units).toBeGreaterThan(0);
      expect(routes).toBeGreaterThan(0);
    }, 300_000);
  }
});
