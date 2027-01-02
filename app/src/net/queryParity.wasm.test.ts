// Solo-vs-online parity test (#5383): drives the same game position through both `WasmClient` and a real
// `RemoteClient` wired to a real WASM `BrowserHost` via `FakeSocket`, asserting identical answers across
// every `RequiredParityQuery` (`validate` is excluded because it intentionally differs online).
//
// Typing `PARITY_CASES` as `Record<RequiredParityQuery, ...>` guarantees that adding a new required query
// on `GameClient` without adding a parity case here fails `tsc`.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { RequiredParityQuery } from '../client';
import { fromOffset, tileIndex, within } from '../hex';
import { aiDealTarget, aiDealTargetForTerms, ASKING_FOR_PRICE, buildResourceTradeRows } from '../quickTrade';
import { RemoteClient } from '../remote';
import { coreFixture } from '../test/coreFixture';
import { blankMap, connectForTrade, createState, idxOf, makeStandardSetup, meetAll, refreshVision } from '../test/fixtureEngine';
import { FakeSocket } from '../test/fakeSocket';
import type { PlayerView, ResourceTerm } from '../types';
import { WasmClient } from '../wasmClient';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));

interface HostEngine {
  new_game(setup: string): void;
  save_game(): string;
  open_guest_seats(): void;
  connect(local: boolean, now: number): number;
  receive(conn: number, text: string, now: number): void;
  drain(now: number): string;
  free(): void;
}

interface ParityEnv {
  solo: WasmClient;
  remote: RemoteClient;
  seat: number;
  view: PlayerView;
  pump(): void;
  aiPlayer: number;
  enemyCityId: number;
  enemyCityHex: { q: number; r: number };
  ownCityId: number;
  attackerId: number;
  enemyUnitHex: { q: number; r: number };
}

const PARITY_CASES: Record<RequiredParityQuery, (env: ParityEnv) => void> = {
  forecast({ solo, remote, seat, pump, attackerId, enemyUnitHex }) {
    const expected = solo.forecast(seat, attackerId, enemyUnitHex, 'Melee');
    expect(expected).not.toBeNull();
    expect(remote.forecast(seat, attackerId, enemyUnitHex, 'Melee')).toBeNull();
    pump();
    expect(remote.forecast(seat, attackerId, enemyUnitHex, 'Melee')).toEqual(expected);
  },

  assault({ solo, remote, seat, pump, attackerId, enemyCityHex }) {
    const expected = solo.assault(seat, attackerId, enemyCityHex, 'Melee', []);
    expect(expected).not.toBeNull();
    expect(remote.assault(seat, attackerId, enemyCityHex, 'Melee', [])).toBeNull();
    pump();
    expect(remote.assault(seat, attackerId, enemyCityHex, 'Melee', [])).toEqual(expected);
  },

  combinedForecast({ solo, remote, seat, pump, attackerId, enemyUnitHex }) {
    const attacks = [{ kind: 'Melee' as const, unit: attackerId }];
    const expected = solo.combinedForecast(seat, enemyUnitHex, attacks, 1);
    expect(expected).not.toBeNull();
    expect(remote.combinedForecast(seat, enemyUnitHex, attacks, 1)).toBeNull();
    pump();
    expect(remote.combinedForecast(seat, enemyUnitHex, attacks, 1)).toEqual(expected);
  },

  razeLostAircraft({ solo, remote, seat, pump, ownCityId }) {
    const expected = solo.razeLostAircraft(seat, ownCityId, []);
    expect(expected).not.toBeNull();
    expect(remote.razeLostAircraft(seat, ownCityId, [])).toBeNull();
    pump();
    expect(remote.razeLostAircraft(seat, ownCityId, [])).toEqual(expected);
  },

  dealQuote({ solo, remote, seat, pump, aiPlayer }) {
    expect(remote.dealQuoteCapabilities()).toEqual(solo.dealQuoteCapabilities());
    const expected = solo.dealQuote(seat, aiPlayer, 'Peace', 0);
    expect(expected.status).toBe('done');
    expect(remote.dealQuote(seat, aiPlayer, 'Peace', 0)).toEqual({ status: 'asking' });
    pump();
    expect(remote.dealQuote(seat, aiPlayer, 'Peace', 0)).toEqual(expected);
  },

  settlementAnswer({ solo, remote, seat, pump, aiPlayer, enemyCityId }) {
    const expected = solo.settlementAnswer(seat, aiPlayer, [enemyCityId], null);
    expect(expected.status).toBe('done');
    expect(expected.status === 'done' && expected.value).not.toBeNull();

    expect(remote.settlementAnswer(seat, aiPlayer, [enemyCityId], null)).toEqual({ status: 'asking' });
    pump();
    expect(remote.settlementAnswer(seat, aiPlayer, [enemyCityId], null)).toEqual(expected);
  },

  settlementFill({ solo, remote, seat, pump, aiPlayer }) {
    const req = { cities: [], payer: aiPlayer, recipient: seat, impose: false, locks: {} };
    const expected = solo.settlementFill(seat, req);
    expect(expected.status).toBe('done');
    expect(expected.status === 'done' && expected.value).not.toBeNull();

    expect(remote.settlementFill(seat, req)).toEqual({ status: 'asking' });
    pump();
    expect(remote.settlementFill(seat, req)).toEqual(expected);
  },
};

describe.skipIf(!available)('solo vs online query parity (WASM)', () => {
  it('matches WasmClient and RemoteClient <-> BrowserHost across every RequiredParityQuery', async () => {
    const mod = (await import('../wasm-pkg/legatum.js')) as unknown as {
      BrowserHost: new (save?: string | null) => HostEngine;
      Game: new (setup: string) => unknown & { free?(): void };
    } & { Game: { standard_setup(...args: string[]): string; load(json: string): unknown } };

    // Build a deterministic save with player 0 at War with AI player 2:
    // - Player 0 occupies an AI non-capital city (so settlement_answer & settlement_fill are live),
    // - Player 0 has a melee unit adjacent to both an enemy unit and an enemy city (for forecast/assault/combinedForecast).
    const setup = JSON.parse(mod.Game.standard_setup('77', 'India', 'Byzantium', 'Ada', 'Bo'));
    setup.players = setup.players.map((p: { is_human?: boolean }, i: number) => ({ ...p, is_human: i < 2 }));
    const seedHost = new mod.BrowserHost(null);
    seedHost.new_game(JSON.stringify(setup));
    const save = JSON.parse(seedHost.save_game());
    seedHost.free();
    delete save.archive;

    const seat = 1; // Real non-local guest seat.
    const aiPlayer = 2;
    const aiTeam = save.players[aiPlayer].team;
    const myTeam = save.players[seat].team;
    save.diplomacy.contacts.push([myTeam, aiTeam]);
    const rel = save.diplomacy.relations.find(
      (r: { a: number; b: number }) => (r.a === myTeam && r.b === aiTeam) || (r.a === aiTeam && r.b === myTeam),
    );
    if (rel) {
      rel.state = 'War';
      rel.effective_turn = 1;
      rel.war_id = 1;
      rel.declarers = [myTeam];
    } else {
      save.diplomacy.relations.push({ a: Math.min(myTeam, aiTeam), b: Math.max(myTeam, aiTeam), state: 'War', effective_turn: 1, guarantee_until: 0, version: 0, war_id: 1, declarers: [myTeam] });
    }
    save.setup.deals = true;
    save.players[aiPlayer].faction = 'Athens';
    save.players[aiPlayer].gold = 250;

    // Locate an enemy city and a passable neighbor for our melee attacker + an adjacent enemy unit.
    const cities = Object.values(save.cities) as { id: number; owner: number; pos: { q: number; r: number }; is_capital: boolean; original_capital: boolean; hp: number; max_hp: number }[];
    const ownCity = cities.find((c) => c.owner === seat)!;
    const aiCap = cities.find((c) => c.owner === aiPlayer)!;
    const tileAt = (q: number, r: number) => {
      const idx = tileIndex({ q, r }, save.map.width, save.map.height);
      return idx >= 0 ? (save.map.tiles[idx] as { terrain: string } | undefined) : undefined;
    };
    const dirs = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]] as const;
    const passable = (q: number, r: number) => {
      const t = tileAt(q, r);
      return !!t && t.terrain !== 'Ocean' && t.terrain !== 'Coast' && t.terrain !== 'Mountains';
    };
    const neighbors = dirs
      .map(([dq, dr]) => ({ q: aiCap.pos.q + dq, r: aiCap.pos.r + dr }))
      .filter((h) => passable(h.q, h.r) && cities.every((c) => c.pos.q !== h.q || c.pos.r !== h.r));
    const attackerHex = neighbors[0]!;
    const occupiedHex = neighbors[1]!;
    const enemyUnitHex = dirs
      .map(([dq, dr]) => ({ q: attackerHex.q + dq, r: attackerHex.r + dr }))
      .find((h) =>
        passable(h.q, h.r)
        && (h.q !== aiCap.pos.q || h.r !== aiCap.pos.r)
        && (h.q !== occupiedHex.q || h.r !== occupiedHex.r)
        && cities.every((c) => c.pos.q !== h.q || c.pos.r !== h.r),
      )!;

    // Add an occupied AI city owned by guest `seat` (so settlementFill has a returned city to pay for).
    const nextCityId = Math.max(...cities.map((c) => c.id)) + 1;
    save.next_city_id = Math.max(save.next_city_id ?? 0, nextCityId + 1);
    save.cities[String(nextCityId)] = {
      ...aiCap,
      id: nextCityId,
      name: 'Chalco',
      founder: aiPlayer,
      owner: seat,
      occupied_from: aiPlayer,
      pos: occupiedHex,
      is_capital: false,
      original_capital: false,
    };

    // Mark both AI cities in guest `seat`'s tile_memory so knows_city is true without touching 64-bit explored bitsets.
    const memLen = save.map.tiles.length;
    if (!Array.isArray(save.players[seat].tile_memory) || save.players[seat].tile_memory.length < memLen) {
      save.players[seat].tile_memory = Array.from({ length: memLen }, () => null);
    }
    for (const h of [aiCap.pos, occupiedHex, attackerHex, enemyUnitHex]) {
      const idx = tileIndex(h, save.map.width, save.map.height);
      if (idx >= 0) {
        save.players[seat].tile_memory[idx] = { owner: aiPlayer, ruin: false, improved: false, terrain_improvement: null, pillaged: false, city: null };
      }
    }
    save.diplomacy.limited ??= { tolls: [], conquests: [] };
    (save.diplomacy.limited.tolls ??= []).push({
      a: Math.min(myTeam, aiTeam),
      b: Math.max(myTeam, aiTeam),
      since: 1,
      units_lost: [0, 0],
      cities_destroyed: [0, 0],
    });

    // Place a friendly melee unit at attackerHex and an enemy melee unit at enemyUnitHex.
    const units = Object.values(save.units) as { id: number; owner: number; kind: string; pos: { q: number; r: number }; hp: number; max_hp: number; moves_left: number; max_moves: number }[];
    const sampleUnit = units.find((u) => u.kind === 'Spearman' || u.kind === 'Scout') ?? units[0]!;
    const attackerId = Math.max(...units.map((u) => u.id)) + 1;
    const enemyUnitId = attackerId + 1;
    save.next_unit_id = Math.max(save.next_unit_id ?? 0, enemyUnitId + 1);
    save.units[String(attackerId)] = { ...sampleUnit, id: attackerId, owner: seat, kind: 'Spearman', pos: attackerHex, hp: 100, max_hp: 100, moves_left: 2, max_moves: 2, acted: false };
    save.units[String(enemyUnitId)] = { ...sampleUnit, id: enemyUnitId, owner: aiPlayer, kind: 'Spearman', pos: enemyUnitHex, hp: 100, max_hp: 100, moves_left: 2, max_moves: 2, acted: false };

    const saveJson = JSON.stringify(save);

    // 1. Local WasmClient
    const solo = new WasmClient(mod.Game as never);
    solo.load(saveJson);

    // 2. Real RemoteClient <-> real BrowserHost over FakeSocket
    const host = new mod.BrowserHost(saveJson);
    host.open_guest_seats();
    const conn = host.connect(false, 0);
    const socket = new FakeSocket('ws://parity/ws');
    let sentCursor = 0;
    const pump = () => {
      while (sentCursor < socket.sent.length) {
        const msg = socket.sent[sentCursor++]!;
        host.receive(conn, JSON.stringify(msg), 0);
        for (const frame of JSON.parse(host.drain(0)) as { conn: number; texts: string[] }[]) {
          if (frame.conn !== conn) continue;
          for (const text of frame.texts) socket.push(JSON.parse(text));
        }
      }
    };

    const remote = new RemoteClient(seat, 'Bo', socket.url, () => socket);
    remote.connect();
    socket.open();
    pump();

    const env: ParityEnv = {
      solo,
      remote,
      seat,
      view: remote.view(),
      pump,
      aiPlayer,
      enemyCityId: nextCityId,
      enemyCityHex: aiCap.pos,
      ownCityId: ownCity.id,
      attackerId,
      enemyUnitHex,
    };

    try {
      for (const name of Object.keys(PARITY_CASES) as RequiredParityQuery[]) {
        PARITY_CASES[name](env);
      }
    } finally {
      remote.disconnect(false);
      host.free();
      solo.dispose();
    }
  });

  it('matches solo and online QuickTrade Iron and Food quotes when a non-first AI teammate holds the trade connection (#5385, #5419)', async () => {
    const mod = (await import('../wasm-pkg/legatum.js')) as unknown as {
      BrowserHost: new (save?: string | null) => HostEngine;
      Game: new (setup: string) => unknown & { free?(): void };
    };

    // 4-player save: two human seats on team 0 (0 = host, 1 = guest), two living AI teammates on
    // team 1 (2 = first AI seat cut off by ocean with 0 Iron, 3 = second AI seat connected by road
    // holding 80 Iron and Food surplus).
    const setup = makeStandardSetup('705385', 'India', 'Byzantium', 'Ada', 'Bo');
    setup.deals = true;
    setup.width = 24;
    setup.height = 16;
    setup.players = [
      { ...setup.players[0]!, team: 0, is_human: true, name: 'Ada', faction: 'India' },
      { ...setup.players[1]!, team: 0, is_human: true, name: 'Bo', faction: 'Byzantium' },
      { ...setup.players[2]!, team: 1, is_human: false, name: 'Cy', faction: 'Athens' },
      { ...setup.players[3]!, team: 1, is_human: false, name: 'Di', faction: 'Rome' },
    ];
    const s = createState(setup);
    blankMap(s, 'Grassland');
    s.owner.fill(-1);
    s.tileCity.fill(-1);
    s.ruin.fill(0);
    s.wonder = undefined;
    s.units = [];
    s.nextUnitId = 0;
    s.resource = Array(s.width * s.height).fill(null);
    s.cities = [fromOffset(3, 6), fromOffset(8, 6), fromOffset(19, 3), fromOffset(14, 10)].map((pos, owner) => ({
      id: owner, owner, founder: owner, name: ['Delhi', 'Constantinople', 'Athens', 'Rome'][owner]!, pos,
      population: 5, food: 0, prod: 0, producing: null, bought: null, buildings: ['Market'], hp: 200,
      grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0,
    }));
    s.nextCityId = 4;
    for (const c of s.cities) {
      for (const h of within(c.pos, 1)) {
        s.owner[idxOf(s, h)] = c.owner;
        s.tileCity[idxOf(s, h)] = c.id;
      }
    }
    // Isolate the first AI seat's city with Ocean so only the second AI teammate is connected for both Iron and Food.
    const aiFirstCity = s.cities[2]!.pos;
    for (const h of within(aiFirstCity, 2)) {
      if (h.q === aiFirstCity.q && h.r === aiFirstCity.r) continue;
      if (within(aiFirstCity, 1).some((n) => n.q === h.q && n.r === h.r)) continue;
      const i = idxOf(s, h);
      if (i >= 0 && i < s.terrain.length) s.terrain[i] = 'Ocean';
    }
    for (const p of s.players) {
      p.gold = 1000;
      p.techs = p.id === 2 ? [] : ['IronWorking'];
    }
    s.players[1]!.stock = { Iron: 40 };
    s.players[2]!.stock = {};
    s.players[3]!.stock = { Iron: 80 };
    connectForTrade(s);
    refreshVision(s);
    meetAll(s);
    const saveJson = coreFixture(s);

    const seat = 1; // Real non-local guest seat.
    const aiFirst = 2;
    const aiSecond = 3;

    const solo = new WasmClient(mod.Game as never);
    solo.load(saveJson);

    const host = new mod.BrowserHost(saveJson);
    host.open_guest_seats();
    const conn = host.connect(false, 0);
    const socket = new FakeSocket('ws://parity-5385/ws');
    let sentCursor = 0;
    const pump = () => {
      while (sentCursor < socket.sent.length) {
        const msg = socket.sent[sentCursor++]!;
        host.receive(conn, JSON.stringify(msg), 0);
        for (const frame of JSON.parse(host.drain(0)) as { conn: number; texts: string[] }[]) {
          if (frame.conn !== conn) continue;
          for (const text of frame.texts) socket.push(JSON.parse(text));
        }
      }
    };

    const remote = new RemoteClient(seat, 'Bo', socket.url, () => socket);
    remote.connect();
    socket.open();
    pump();

    try {
      expect(remote.dealQuoteCapabilities()).toEqual({ deals: true, gpt: true, trade: true, teammates: true });

      const view = remote.view();
      expect(view.diplomacy.commercial_partners).toContain(aiSecond);
      expect(view.diplomacy.commercial_partners).not.toContain(aiFirst);
      expect(aiDealTarget(view, 1)?.id).toBe(aiFirst);
      expect(aiDealTargetForTerms(view, 1, [{ resource: 'Iron', amount: -10 }])?.id).toBe(aiSecond);
      expect(aiDealTargetForTerms(view, 1, [{ resource: 'Iron', amount: 10 }])?.id).toBe(aiSecond);
      expect(aiDealTargetForTerms(view, 1, [], 1)?.id).toBe(aiSecond);
      expect(aiDealTargetForTerms(view, 1, [], -1)?.id).toBe(aiSecond);

      // Direct quote parity targeting the second AI teammate for both Iron and Food.
      const buyTerms: ResourceTerm[] = [{ resource: 'Iron', amount: -10 }];
      const expectedIron = solo.dealQuote(seat, aiSecond, 'Trade', 0, buyTerms);
      expect(expectedIron.status === 'done' && expectedIron.value.acceptable).toBe(true);
      expect(remote.dealQuote(seat, aiSecond, 'Trade', 0, buyTerms)).toEqual({ status: 'asking' });
      pump();
      expect(remote.dealQuote(seat, aiSecond, 'Trade', 0, buyTerms)).toEqual(expectedIron);

      for (const food of [1, -1] as const) {
        const expectedFood = solo.dealQuote(seat, aiSecond, 'Trade', 0, [], food);
        expect(expectedFood.status).toBe('done');
        expect(remote.dealQuote(seat, aiSecond, 'Trade', 0, [], food)).toEqual({ status: 'asking' });
        pump();
        expect(remote.dealQuote(seat, aiSecond, 'Trade', 0, [], food)).toEqual(expectedFood);
      }

      // QuickTrade row parity across Iron and Food, buy/sell, and lump/gpt using the unified GameClient.dealQuote API.
      const resolveOnlineRows = (item: 'Iron' | 'Food', side: 'buy' | 'sell', mode: 'lump' | 'gpt') => {
        for (let round = 0; round < 16; round++) {
          const rows = buildResourceTradeRows(view, [], remote, side, item, mode);
          if (!rows.some((r) => r.reason === ASKING_FOR_PRICE)) return rows;
          pump();
        }
        return buildResourceTradeRows(view, [], remote, side, item, mode);
      };

      for (const item of ['Iron', 'Food'] as const) {
        for (const side of ['buy', 'sell'] as const) {
          for (const mode of ['lump', 'gpt'] as const) {
            const soloRows = buildResourceTradeRows(solo.view(seat), [], solo, side, item, mode);
            const onlineRows = resolveOnlineRows(item, side, mode);
            expect(onlineRows, `${item}/${side}/${mode}`).toEqual(soloRows);
            const teamRow = onlineRows.find((r) => r.team === 1);
            expect(teamRow?.status, `${item}/${side}/${mode}`).not.toBe('no_quotes');
            expect(teamRow?.status, `${item}/${side}/${mode}`).not.toBe('unavailable');
          }
        }
      }
    } finally {
      remote.disconnect(false);
      host.free();
      solo.dispose();
    }
  });
});
