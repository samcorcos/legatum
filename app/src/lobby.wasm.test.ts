// Parity of the Rust game setup rules (`crates/client/src/lobby.rs`, through `Game.lobby_call`) with the TypeScript
// lobby they port (`lobby.ts`, `lobbySeats.ts`, the phone's `opponentsSummary`). The native phone screens build their
// New game page from the Rust; this test keeps the two in step on random sequences of changes.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { FACTIONS } from './data';
import {
  addSlot, buildSetup, gameLine, mapSizeLabel, newLobby, notes, problems, removeSlot, setBlitz, setDifficulty,
  setIndustry, setMapSize, setMissions, setMobilization, setProvinces, setSlot, activeCount, type Lobby, type MapSizeId, type Slot,
} from './lobby';
import { sharedTeams, teamCount, teamLabels, sheetTeams, watchingAll } from './lobbySeats';
import { opponentsSummary } from './mobile/pregame/OpponentsPage';
import { blitzCardLines } from './score';
import { OWN_EVERYTHING, STARTERS_ONLY, STARTER_FACTIONS } from './purchases';
import type { AiDifficulty } from './types';

const pkg = new URL('./wasm-pkg/legatum.js', import.meta.url);
const available = existsSync(fileURLToPath(pkg));
let lobbyCall: (request: string) => string;

type Page = {
  lobby: Lobby; standardLine: string; blitzLine: string; blitzLines: string[]; notes: string[]; problems: string[];
  empires: number; mapLabel: string; opponents: string; sharedTeams: boolean; teamCount: number; watching: boolean;
  seats: { teamLabel: number; teams: { team: number; label: number; isNew: boolean }[] }[];
};
type Change = Record<string, unknown> & { m: string };

const call = <T>(request: object): T => JSON.parse(lobbyCall(JSON.stringify(request))) as T;

/** `newLobby` with `level` as the stored preference (the test runner keeps no storage): human seats take the level
 * too, as `freeForAll` gives them the lobby's. */
function tsNew(seed: string, level: AiDifficulty): Lobby {
  const l = setDifficulty(newLobby('solo', seed), level);
  return { ...l, slots: l.slots.map((s) => (s.kind === 'ai' ? s : { ...s, difficulty: level })) };
}

/** Fields left out when false or absent on either side. */
function normal(l: Lobby): unknown {
  const clean = (o: object) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined && v !== false));
  return { ...clean(l), slots: l.slots.map((s: Slot) => clean(s)) };
}

/** The TypeScript side of one change, as the phone's setup page makes it. */
function applyTs(l: Lobby, c: Change): Lobby {
  switch (c.m) {
    case 'set_slot': return setSlot(l, c.seat as number, c.patch as Partial<Slot>);
    case 'add_slot': return addSlot(l);
    case 'remove_slot': return removeSlot(l, c.seat as number);
    case 'set_difficulty': return setDifficulty(l, c.level as AiDifficulty);
    case 'set_map_size': return setMapSize(l, c.size as MapSizeId);
    case 'set_blitz': return setBlitz(l, c.on as boolean);
    case 'set_industry': return setIndustry(l, c.on as boolean);
    case 'set_provinces': return setProvinces(l, c.on as boolean);
    case 'set_missions': return setMissions(l, c.on as boolean);
    case 'set_mobilization': return setMobilization(l, c.on as boolean);
    case 'set_seed': return { ...l, seed: (c.seed as string).trim() };
    case 'teams_off': return { ...l, slots: l.slots.map((s, i) => ({ ...s, team: i })) };
    default: throw new Error(c.m);
  }
}

/** A small seeded generator, so a failure names the run that found it. */
function rng(seed: number) {
  let x = seed >>> 0 || 1;
  return (n: number) => { x ^= x << 13; x >>>= 0; x ^= x >>> 17; x ^= x << 5; x >>>= 0; return x % n; };
}

function randomChange(l: Lobby, pick: (n: number) => number): Change {
  const seat = pick(l.slots.length);
  const factions = ['Random', ...FACTIONS];
  switch (pick(15)) {
    case 0: return { m: 'add_slot' };
    case 1: return { m: 'remove_slot', seat };
    case 2: return { m: 'set_difficulty', level: (['Easy', 'Normal', 'Hard'] as const)[pick(3)] };
    case 3: return { m: 'set_map_size', size: (['Small', 'Standard', 'Large'] as const)[pick(3)] };
    case 4: return { m: 'set_blitz', on: pick(2) === 1 };
    case 5: return { m: 'set_slot', seat, patch: { faction: factions[pick(factions.length)] } };
    case 6: return { m: 'set_slot', seat, patch: { team: pick(8) } };
    case 7: return { m: 'set_slot', seat: 0, patch: { kind: pick(2) ? 'ai' : 'you' } };
    case 8: return { m: 'set_slot', seat, patch: { name: pick(3) ? `AI ${seat + 1}` : 'Hannibal' } };
    case 9: return { m: 'teams_off' };
    case 10: return { m: 'set_industry', on: pick(2) === 1 };
    case 11: return { m: 'set_provinces', on: pick(2) === 1 };
    case 12: return { m: 'set_mobilization', on: pick(2) === 1 };
    case 13: return { m: 'set_missions', on: pick(2) === 1 };
    default: return { m: 'set_seed', seed: pick(5) ? String(pick(1_000_000)) : ' 42 ' };
  }
}

function expectSame(l: Lobby, page: Page) {
  expect(normal(page.lobby)).toEqual(normal(l));
  expect(page.standardLine).toBe(gameLine({ ...l, blitz: false }));
  expect(page.blitzLine).toBe(gameLine({ ...l, blitz: true }));
  expect(page.notes).toEqual(notes(l));
  expect(page.problems).toEqual(problems(l, OWN_EVERYTHING));
  expect(page.empires).toBe(activeCount(l));
  expect(page.mapLabel).toBe(mapSizeLabel(l.mapSize));
  expect(page.opponents).toBe(opponentsSummary(l));
  expect(page.sharedTeams).toBe(sharedTeams(l));
  expect(page.teamCount).toBe(teamCount(l));
  expect(page.watching).toBe(watchingAll(l));
  const label = teamLabels(l);
  page.seats.forEach((seat, i) => {
    expect(seat.teamLabel).toBe(label(l.slots[i]!.team));
    expect(seat.teams).toEqual(sheetTeams(l, i).map((t) => ({ team: t.team, label: label(t.team), isNew: t.isNew })));
  });
  if (problems(l, OWN_EVERYTHING).length) return;
  const ts = buildSetup(l, OWN_EVERYTHING);
  const rust = call<{ seed: number | string; width: number; height: number; blitz?: boolean; industry?: boolean; barbarians: boolean; deals: boolean; turn_limit: null; rule_experiments?: { provinces?: boolean; mobilization?: boolean; missions?: boolean }; players: { name: string; faction: string; team: number; is_human: boolean; difficulty?: string }[] }>({ m: 'setup', lobby: page.lobby });
  expect(String(rust.seed)).toBe(ts.seed);
  expect([rust.width, rust.height, !!rust.blitz, !!rust.industry, rust.barbarians, rust.deals, rust.turn_limit])
    .toEqual([ts.width, ts.height, !!ts.blitz, !!ts.industry, ts.barbarians, ts.deals, ts.turn_limit]);
  expect([Boolean(rust.rule_experiments?.provinces), Boolean(rust.rule_experiments?.mobilization), Boolean(rust.rule_experiments?.missions)])
    .toEqual([Boolean(ts.rule_experiments?.provinces), Boolean(ts.rule_experiments?.mobilization), Boolean(ts.rule_experiments?.missions)]);
  expect(rust.players.map((p) => ({ name: p.name, faction: p.faction, team: p.team, is_human: p.is_human, difficulty: p.difficulty ?? 'Normal' })))
    .toEqual(ts.players.map((p) => ({ name: p.name, faction: p.faction, team: p.team, is_human: p.is_human, difficulty: p.difficulty ?? 'Normal' })));
}

describe.skipIf(!available)('the Rust game setup agrees with the TypeScript lobby', () => {
  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = (await import(/* @vite-ignore */ path)) as { default(init: object): Promise<unknown>; Game: { lobby_call(request: string): string } };
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    lobbyCall = (request) => mod.Game.lobby_call(request);
  });

  it('starts the same new game, and describes Blitz the same way', () => {
    for (const level of ['Easy', 'Normal', 'Hard'] as const) {
      const ts = tsNew('123456789', level);
      const page = call<Page>({ m: 'new', mode: 'solo', seed: '123456789', level });
      expectSame(ts, page);
      expect(page.blitzLines).toEqual(blitzCardLines());
    }
  });

  it('agrees on Beta toggles across Standard, map sizes, and Blitz gating', () => {
    let ts = tsNew('777', 'Hard');
    let page = call<Page>({ m: 'new', mode: 'solo', seed: '777', level: 'Hard' });
    const step = (change: Change) => {
      ts = applyTs(ts, change);
      page = call<Page>({ m: 'apply', lobby: page.lobby, change });
      expectSame(ts, page);
    };
    // Map size changes preserve enabled experiments.
    step({ m: 'set_missions', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments?.missions).toBe(true);
    step({ m: 'set_industry', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).industry).toBe(true);
    step({ m: 'set_provinces', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toMatchObject({ provinces: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments?.mobilization).toBeFalsy();
    step({ m: 'set_map_size', size: 'Large' });
    expect(buildSetup(ts, OWN_EVERYTHING).industry).toBe(true);
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toMatchObject({ provinces: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments?.mobilization).toBeFalsy();
    step({ m: 'set_mobilization', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toMatchObject({ provinces: true, mobilization: true, missions: true });
    step({ m: 'set_provinces', on: false });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toMatchObject({ mobilization: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments?.provinces).toBeFalsy();
    step({ m: 'set_provinces', on: true });
    // Switching to Blitz clears all flags and blocks re-enabling them.
    step({ m: 'set_blitz', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).industry).toBeFalsy();
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toBeUndefined();
    step({ m: 'set_industry', on: true });
    step({ m: 'set_provinces', on: true });
    step({ m: 'set_mobilization', on: true });
    step({ m: 'set_missions', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).industry).toBeFalsy();
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toBeUndefined();
    // Switching back to Standard re-allows enabling them.
    step({ m: 'set_blitz', on: false });
    step({ m: 'set_provinces', on: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments).toMatchObject({ provinces: true });
    expect(buildSetup(ts, OWN_EVERYTHING).rule_experiments?.mobilization).toBeFalsy();
  });

  it('makes the same changes on 400 random runs of 30 changes', () => {
    for (let run = 1; run <= 400; run++) {
      const pick = rng(run * 7919);
      let ts = tsNew(String(run * 1_000_003), 'Hard');
      let page = call<Page>({ m: 'new', mode: 'solo', seed: String(run * 1_000_003), level: 'Hard' });
      for (let step = 0; step < 30; step++) {
        const change = randomChange(ts, pick);
        ts = applyTs(ts, change);
        page = call<Page>({ m: 'apply', lobby: page.lobby, change });
        try { expectSame(ts, page); } catch (error) {
          throw new Error(`run ${run}, step ${step}, ${JSON.stringify(change)}: ${String(error)}`);
        }
      }
    }
  }, 60_000);

  it('agrees on owned-faction filtering for Random human seats (including >6 human starter repetition)', () => {
    for (let seed = 1; seed <= 25; seed++) {
      const l = setSlot(tsNew(String(seed), 'Hard'), 0, { faction: 'Random' });
      const ts = buildSetup(l, STARTERS_ONLY);
      const rust = call<{ players: { faction: string; is_human: boolean }[] }>({
        m: 'setup',
        lobby: l,
        owned: [...STARTER_FACTIONS],
      });
      expect(ts.players.map((p) => p.faction)).toEqual(rust.players.map((p) => p.faction));
      expect(STARTER_FACTIONS).toContain(ts.players[0]!.faction);
    }
    let eight = setMapSize(newLobby('host', '11'), 'Large');
    for (let i = 0; i < 8; i++) eight = setSlot(eight, i, { kind: i === 0 ? 'you' : 'human', faction: 'Random', team: i });
    const tsEight = buildSetup(eight, STARTERS_ONLY);
    const rustEight = call<{ players: { faction: string }[] }>({
      m: 'setup',
      lobby: eight,
      owned: [...STARTER_FACTIONS],
    });
    expect(tsEight.players.map((p) => p.faction)).toEqual(rustEight.players.map((p) => p.faction));
    expect(tsEight.players.every((p) => STARTER_FACTIONS.includes(p.faction))).toBe(true);
  });
});
