import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { fromOffset, hexAt, neighbors } from '../hex';
import type { Order, Terrain } from '../types';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { idxOf, loadFixturePair, blankMap } from './fixtureEngine';
import { ROAD_NODE } from './fixtureEngine';
import { createState, makeStandardSetup, spawnUnit, stateFromCore } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

/** A 36x24 map with a ridge, a lake, hills and forest, and eight cities of two empires. */
function world(): MState {
  const setup = makeStandardSetup('4417', 'Mongols', 'India', 'A', 'B');
  setup.width = 36; setup.height = 24;
  setup.players = setup.players.slice(0, 2).map((p, team) => ({ ...p, team, is_human: true }));
  const s = createState(setup);
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  s.knownOwner = {}; s.knownCities = {}; s.knownRuins = {};
  for (const r of setup.height === 24 ? [...Array(24).keys()] : []) {
    const set = (c: number, t: Terrain) => { s.terrain[idxOf(s, fromOffset(c, r))] = t; };
    if (r !== 11 && r !== 12) set(17, r % 3 === 0 ? 'Ocean' : 'Mountains');
    if (r > 3 && r < 9) { set(9, 'Hills'); set(10, 'Forest'); set(26, 'Hills'); }
  }
  for (const [c, r] of [[6, 14], [7, 15], [27, 6], [28, 7]] as const) s.terrain[idxOf(s, fromOffset(c, r))] = 'Hills';
  for (const relation of s.diplomacy?.relations ?? []) relation.state = 'Peace';
  for (const p of s.players) p.explored.fill(1);
  return s;
}

function city(s: MState, owner: number, col: number, row: number, extra: Partial<MCity> = {}) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos: fromOffset(col, row),
    population: 2, food: 0, prod: 0, producing: null, bought: null, buildings: [],
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: s.cities.every((o) => o.owner !== owner), foundedTurn: 1, resistance: 0, ...extra,
  };
  s.cities.push(c);
  s.owner[idxOf(s, c.pos)] = owner; s.tileCity[idxOf(s, c.pos)] = c.id;
  return c;
}

function hallWorld() {
  const s = world();
  const hall = city(s, 0, 5, 12, { buildings: ['YamRelayStation'] });
  s.players[0].hallCity = hall.id;
  for (const [o, c, r] of [[0, 12, 5], [0, 12, 19], [1, 30, 4], [1, 31, 12], [1, 29, 20], [0, 24, 10], [1, 4, 3]] as const) city(s, o, c, r);
  spawnUnit(s, 0, 'Settler', fromOffset(1, 22), false);
  spawnUnit(s, 1, 'Settler', fromOffset(34, 22), false);
  return { s, hall };
}

const load = (s: MState) => loadFixturePair(s, makeCore).core;

const roadsOf = (c: WasmClient, p = 0) => c.view(p).tiles.map((t) => t.road ?? 0);
/** Every road link has its other half on the neighbouring tile. */
function expectMutual(s: MState, roads: number[]) {
  roads.forEach((road, i) => neighbors(hexAt(i, s.width)).forEach((n, d) => {
    if (road & (1 << d)) expect(roads[idxOf(s, n)] & (1 << ((d + 3) % 6)), `tile ${i}, direction ${d}`).toBeTruthy();
  }));
}
const laid = (es: { type: string }[]) => es.filter((e) => e.type === 'RoadsLaid');

describe.skipIf(!available)('roads: WASM behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('a new Hall lays roads to every city, announced once', () => {
    const { s } = hallWorld();
    const core = load(s);
    expect(laid(core.endTurn({}).events)).toHaveLength(1);
    const roads = roadsOf(core);
    expect(roads.filter((r) => r).length).toBeGreaterThan(40);
    expect(roadsOf(core, 1)).toEqual(roads);
    for (const c of s.cities) expect(roads[idxOf(s, c.pos)] & ROAD_NODE).toBe(ROAD_NODE);
    expectMutual(s, roads);
    core.load(core.save());
    expect(laid(core.endTurn({}).events)).toEqual([]);
  });

  it('cities founded after the Hall are joined the next turn', () => {
    const { s } = hallWorld();
    const core = load(s);
    core.endTurn({});
    const ms = stateFromCore(core.save());
    const added = [city(ms, 1, 21, 20), city(ms, 0, 33, 16)];
    core.load(coreFixture(ms));
    core.endTurn({});
    const roads = roadsOf(core);
    for (const c of added) {
      expect(roads[idxOf(s, c.pos)] & ROAD_NODE, c.name).toBe(ROAD_NODE);
      expect(roads[idxOf(s, c.pos)] & (ROAD_NODE - 1), `${c.name} has a link`).not.toBe(0);
    }
    expectMutual(s, roads);
  });

  it('a unit that starts on a road moves one tile further along it', () => {
    const { s } = hallWorld();
    const core = load(s);
    core.endTurn({});
    const ms = stateFromCore(core.save());
    const at = (name: string) => ms.cities.find((c) => c.name === name)!.pos;
    const a = spawnUnit(ms, 0, 'Spearman', at('C1'), false);
    const b = spawnUnit(ms, 1, 'Scout', at('C5'), false);
    a.goto = at('C2');
    b.goto = at('C2');
    // The Scout crosses the Station owner's land.
    Object.assign(ms.diplomacy!, { open_borders: [[0, 1]] });
    core.load(coreFixture(ms));
    const { max_moves: spearman } = core.view(0).units.find((u) => u.id === a.id)!;
    const { max_moves: scout } = core.view(1).units.find((u) => u.id === b.id)!;
    const roads = roadsOf(core);
    const events = core.endTurn({}).events;
    for (const [unit, moves] of [[a, spearman], [b, scout]] as const) {
      const steps = events.flatMap((e) => e.type === 'UnitMoved' && e.unit === unit.id && e.to ? [e.to] : []);
      expect(steps, unit.kind).toHaveLength(moves + 1);
      for (const to of steps) expect(roads[idxOf(s, to)], unit.kind).not.toBe(0);
    }
  });

  it('Roadworks link the cities within 8 hexes', () => {
    const s = world();
    city(s, 1, 8, 6, { buildings: ['Roadworks'] });
    for (const [o, c, r] of [[0, 14, 6], [1, 8, 13], [0, 28, 20], [1, 3, 9]] as const) city(s, o, c, r);
    s.players[1].techs = ['Masonry', 'Engineering'];
    s.players[1].gold = 1000;
    spawnUnit(s, 0, 'Settler', fromOffset(1, 22), false);
    spawnUnit(s, 1, 'Settler', fromOffset(34, 22), false);
    const core = load(s);
    expect(laid(core.endTurn({}).events)).toEqual([]);
    const roads = roadsOf(core);
    expect(roads.filter((r) => r).length).toBeGreaterThan(8);
    expect(roads[idxOf(s, s.cities[0].pos)] & ROAD_NODE).toBe(ROAD_NODE);
    // The far city is out of range of every Roadworks.
    expect(roads[idxOf(s, s.cities[3].pos)]).toBe(0);
    expectMutual(s, roads);
  });

  it('Roadworks need Engineering and cost 140', () => {
    const s = world();
    const a = city(s, 0, 8, 6);
    city(s, 1, 28, 20);
    s.players[0].gold = 1000;
    spawnUnit(s, 0, 'Settler', fromOffset(1, 22), false);
    spawnUnit(s, 1, 'Settler', fromOffset(34, 22), false);
    const order: Order = { type: 'SetProduction', city: a.id, item: { kind: 'Building', building: 'Roadworks' } };
    const offered = (core: WasmClient) => core.view(0).cities.find((x) => x.id === a.id)!.detail!.options
      .filter((o) => o.item.kind === 'Building' && o.item.building === 'Roadworks').map((o) => [o.cost, o.buy_cost]);
    s.players[0].techs = [];
    let core = load(s);
    expect(core.validate(0, [order]).map((e) => e.message)).toEqual(['C1 cannot produce Roadworks: Requires Engineering']);
    expect(offered(core)).toEqual([]);
    s.players[0].techs = ['Masonry', 'Engineering'];
    core = load(s);
    expect(core.validate(0, [order])).toEqual([]);
    expect(offered(core)).toEqual([[140, 280]]);
  });
});
