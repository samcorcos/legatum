// Plain sight (user decision 2026-10-23): every unit on a visible tile is seen
// by everyone, Celtic archers included. Unit movement, simultaneous meetings, ranged orders and city garrisons all treat them like any unit.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Event, Faction, Hex, Order, PlayerView, UnitKind } from '../types';
import { fromOffset, neighbors } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from '../test/coreFixture';
import { idxOf, refreshVision, blankMap } from './fixtureEngine';
import { createState, keepAliveCity, makeStandardSetup, spawnUnit, stateFromCore } from './fixtureEngine';
import type { MCity, MState, MUnit } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;
const at = (col: number, row: number) => fromOffset(col, row);

/** P0 Celts (team 0), P1 `rival` (team 1), optionally P2 (team 2); everyone at War unless changed. */
function fixture(rival: Faction = 'Switzerland', players = 2) {
  const setup = makeStandardSetup('7', 'Celts', rival, 'A', 'B');
  setup.width = 20; setup.height = 12;
  setup.players = setup.players.slice(0, players).map((p, i) => ({ ...p, faction: i === 0 ? 'Celts' : i === 1 ? rival : 'India', team: i, is_human: true }));
  const s = createState(setup);
  for (const relation of s.diplomacy!.relations) relation.state = 'War';
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  s.knownOwner = {}; s.knownCities = {}; s.knownRuins = {};
  for (const p of s.players) { p.explored.fill(0); keepAliveCity(s, p.id, at(2 + 6 * p.id, 11)); }
  return s;
}
function unit(s: MState, owner: number, kind: UnitKind, pos: Hex, goto: Hex | null = null): MUnit {
  const u = spawnUnit(s, owner, kind, pos, false); u.goto = goto; return u;
}
function city(s: MState, owner: number, pos: Hex): MCity {
  const c: MCity = { id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos, population: 3, food: 0, prod: 0, producing: null,
    bought: null, buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0 };
  s.cities.push(c);
  for (const h of [pos, ...neighbors(pos)]) { const i = idxOf(s, h); if (i >= 0) { s.owner[i] = owner; s.tileCity[i] = c.id; } }
  return c;
}
/** Plain sight: each player sees exactly the units that stand on tiles they see. */
function expectPlainSight(s: MState, core: WasmClient) {
  const all = stateFromCore(core.save()).units;
  for (const p of s.players) {
    const v = core.view(p.id);
    const visible = all.filter((u) => v.tiles[idxOf(s, u.pos)].visible).map((u) => u.id);
    expect(v.units.map((u) => u.id).sort((a, b) => a - b)).toEqual(visible.sort((a, b) => a - b));
  }
}
function play(s: MState, turns: Record<number, Order[]>[] = [{}]) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  expectPlainSight(s, core);
  const reports: Event[][] = [];
  for (const orders of turns) {
    for (const p of s.players) expect(core.validate(p.id, orders[p.id] ?? [])).toEqual([]);
    const { events, events_by_player } = core.endTurn(orders);
    // Both sides are told about every fight, whoever started it.
    const fights = events.filter((e) => e.type === 'Battle');
    for (const p of [0, 1]) expect(events_by_player![p].filter((e) => e.type === 'Battle')).toEqual(fights);
    expectPlainSight(s, core);
    reports.push(events);
    core.load(core.save());
  }
  return { core, reports };
}
const sees = (v: PlayerView, id: number) => v.units.some((u) => u.id === id);

describe.skipIf(!available)('Celtic archers in plain sight, core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('shows a Celtic archer on a visible tile to a rival, like any unit', () => {
    const s = fixture();
    const h = unit(s, 0, 'Archer', at(5, 5));
    unit(s, 1, 'Spearman', at(4, 5));
    const { core } = play(s);
    expect(sees(core.view(1), h.id)).toBe(true);
  });

  it('fights a unit that walks into a Celtic archer: a battle, no halt', () => {
    const s = fixture();
    const h = unit(s, 0, 'Archer', at(5, 5));
    unit(s, 1, 'Spearman', at(4, 5), at(5, 5));
    const { reports } = play(s);
    expect(reports[0].some((e) => e.type === 'Battle' && e.defender.kind === 'Unit' && e.defender.unit === h.id)).toBe(true);
  });

  it('turns a swap or a shared destination into a meeting engagement', () => {
    const s = fixture();
    unit(s, 0, 'Archer', at(5, 5), at(4, 5));
    unit(s, 1, 'Spearman', at(4, 5), at(5, 5));
    const tile = neighbors(at(12, 5))[0], start = neighbors(tile)[0];
    unit(s, 0, 'Archer', at(12, 5), tile);
    unit(s, 1, 'Spearman', start, tile);
    const { reports } = play(s);
    expect(reports[0].filter((e) => e.type === 'Battle' && e.meeting)).toHaveLength(2);
  });

  it('accepts a ranged order on a visible Celtic archer exactly like one on any enemy unit', () => {
    const s = fixture();
    unit(s, 0, 'Archer', at(5, 5));
    const archer = unit(s, 1, 'Archer', at(7, 5));
    refreshVision(s);
    const core = makeCore(); core.load(coreFixture(s));
    const shot = (target: Hex): Order[] => [{ type: 'RangedAttack', unit: archer.id, target }];
    expect(core.validate(1, shot(at(5, 5)))).toEqual([]);
    expect(core.validate(1, shot(at(6, 4))).map((e) => e.index)).toEqual([0]);
  });

  it('a melee attack on a city a Celtic archer garrisons hits the city while it has HP', () => {
    const s = fixture();
    city(s, 0, at(6, 5));
    const h = unit(s, 0, 'Archer', at(6, 5));
    const spearman = unit(s, 1, 'Spearman', at(5, 5));
    const { reports } = play(s, [{ 1: [{ type: 'MoveUnit', unit: spearman.id, to: at(6, 5) }] }]);
    // The city shields its garrison (Civ 6): the archer is not fought.
    expect(reports[0].some((e) => e.type === 'Battle' && e.defender.kind === 'City')).toBe(true);
    expect(reports[0].some((e) => e.type === 'Battle' && e.defender.kind === 'Unit' && e.defender.unit === h.id)).toBe(false);
  });

  it('a melee attack on a fallen city fights its Celtic archer garrison', () => {
    const s = fixture();
    city(s, 0, at(6, 5)).hp = 0;
    const h = unit(s, 0, 'Archer', at(6, 5));
    const spearman = unit(s, 1, 'Spearman', at(5, 5));
    const { reports } = play(s, [{ 1: [{ type: 'MoveUnit', unit: spearman.id, to: at(6, 5) }] }]);
    expect(reports[0].some((e) => e.type === 'Battle' && e.defender.kind === 'Unit' && e.defender.unit === h.id)).toBe(true);
  });
});
