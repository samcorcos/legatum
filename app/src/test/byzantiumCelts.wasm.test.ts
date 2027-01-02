import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { CityYields, Event, Faction, Order } from '../types';
import { TECHS, unitStatsFor } from '../data';
import { distance, fromOffset, within } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { idxOf, refreshVision, blankMap } from './fixtureEngine';
import { createState, makeStandardSetup, spawnUnit } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

function fixture(first: Faction, second: Faction) {
  const setup = makeStandardSetup('73531', first, second, 'A', 'B');
  setup.width = setup.height = 20;
  setup.players = setup.players.slice(0, 2).map((p, team) => ({ ...p, team, is_human: true }));
  const s = createState(setup);
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0; s.barbarians = undefined;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  for (const relation of s.diplomacy?.relations ?? []) relation.state = 'Peace';
  return s;
}

function city(s: MState, owner: number, col: number, row: number) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${owner}`, pos: fromOffset(col, row),
    population: 2, food: 0, prod: 0, producing: null, bought: null, buildings: [],
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0,
  };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { const i = idxOf(s, h); s.owner[i] = owner; s.tileCity[i] = c.id; }
  return c;
}

function load(s: MState) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core;
}
/** Every yield breakdown adds up to the total beside it. */
function expectSums(y: CityYields) {
  for (const k of ['food', 'production', 'gold', 'science'] as const)
    expect(y.sources.reduce((n, src) => n + src.yields[k], 0), k).toBe(y.total[k]);
}

describe.skipIf(!available)('Byzantium and Celts core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('earns the Science its city breakdown shows, and none from units in rival land', () => {
    const s = fixture('Byzantium', 'Mongols');
    const home = city(s, 0, 4, 4);
    home.buildings = ['University'];
    home.population = 5;
    const owned = city(s, 1, 10, 10);
    spawnUnit(s, 0, 'Spearman', fromOffset(11, 10), false);
    spawnUnit(s, 0, 'Scout', fromOffset(10, 11), false);
    s.players[0].techs = ['Writing', 'Education'];
    s.players[1].techs = ['BronzeWorking', 'Writing', 'Currency'];
    const core = load(s), v = core.view(0);
    const mine = v.cities.find((c) => c.id === home.id)!.detail!.yields;
    const theirs = core.view(1).cities.find((c) => c.id === owned.id)!.detail!.yields;
    expectSums(mine); expectSums(theirs);
    // The home city is the only source: the Spearman and Scout beside the rival's city add nothing.
    const income = v.economy.science_per_turn;
    expect(income.parts).toEqual([[home.name, mine.total.science]]);
    expect(income.total).toBe(mine.total.science);
    const card = (b: string) => v.research.unlocks.find((u) => u.item.kind === 'Building' && u.item.building === b)!;
    const science = ['Library', 'University', 'ResearchLab'].map((b) => card(b).yields.science);
    expect(science[0]).toBeGreaterThan(0);
    expect(science).toEqual([...science].sort((a, b) => a - b));
    expect(card('Library').name).toBe('Library');
    core.endTurn({});
    expect(core.view(0).research.progress).toBe(income.total);
  });

  it('keeps a foreign unit at full strength during Peace and shows Celtic archers normally', () => {
    const s = fixture('Celts', 'Mongols');
    city(s, 0, 4, 4); city(s, 1, 16, 16);
    const intruderTile = fromOffset(5, 4);
    const intruder = spawnUnit(s, 1, 'Spearman', intruderTile, false); intruder.hp = 50;
    const core = load(s);
    expect(core.endTurn({}).events.some((e) => e.type === 'Battle')).toBe(false);
    // A Mongol Spearman does not rest-heal during Peace.
    expect(core.view(1).units.find((u) => u.id === intruder.id)?.hp).toBe(50);

    const fight = fixture('Celts', 'Mongols');
    city(fight, 0, 4, 4); city(fight, 1, 16, 16);
    for (const relation of fight.diplomacy?.relations ?? []) relation.state = 'War';
    const archer = spawnUnit(fight, 0, 'Archer', fromOffset(10, 10), false);
    const target = spawnUnit(fight, 1, 'Spearman', fromOffset(11, 10), false);
    const war = load(fight);
    expect(war.view(1).units.some((u) => u.id === archer.id)).toBe(true);
    const shot: Record<number, Order[]> = { 0: [{ type: 'RangedAttack', unit: archer.id, target: target.pos }] };
    const battles = war.endTurn(shot).events.filter((e): e is Extract<Event, { type: 'Battle' }> => e.type === 'Battle');
    expect(battles).toHaveLength(1);
    // A shot takes no return damage, and no Celtic bonus is added to either side.
    expect(battles[0]).toMatchObject({ attacker: archer.id, ranged: true, damage_to_attacker: 0, defender: { unit: target.id } });
    expect(battles[0].attacker_strength.parts.map(([label]) => label)).toEqual(['Archer (ranged)']);
    expect(battles[0].defender_strength.parts.map(([label]) => label)).toEqual(['Spearman']);
    expect(battles[0].damage_to_defender).toBeGreaterThan(0);
  });

  it('sacks a Celtic conquest and releases its territory', () => {
    const s = fixture('Celts', 'Mongols');
    city(s, 0, 4, 4);
    const captured = city(s, 1, 10, 10); captured.hp = 0;
    for (const relation of s.diplomacy?.relations ?? []) relation.state = 'War';
    const spearman = spawnUnit(s, 0, 'Spearman', fromOffset(9, 10), false);
    const core = load(s);
    const order: Order = { type: 'MoveUnit', unit: spearman.id, to: captured.pos };
    expect(core.validate(0, [order])).toEqual([]);
    const razed = core.endTurn({ 0: [order] }).events.filter((e) => e.type === 'CityRazed');
    expect(razed).toEqual([expect.objectContaining({ city: captured.id, at: captured.pos, by: 0, from: 1 })]);
    expect(core.view(0).cities.some((c) => c.id === captured.id)).toBe(false);
    expect(core.view(0).tiles[idxOf(s, captured.pos)].owner).toBeNull();
  });

  describe('a Celtic sack takes Gold and raises a warband camp', () => {
    /** The Celts (P0) sack P1's city at (10, 10) on the first turn. */
    function sack(s: MState, home = true) {
      if (home) city(s, 0, 4, 4);
      const captured = city(s, 1, 10, 10); captured.hp = 0;
      for (const relation of s.diplomacy?.relations ?? []) relation.state = 'War';
      const spearman = spawnUnit(s, 0, 'Spearman', fromOffset(9, 10), false);
      const core = load(s);
      const b = core.endTurn({ 0: [{ type: 'MoveUnit', unit: spearman.id, to: captured.pos }] });
      const razed = b.events.find((e) => e.type === 'CityRazed') as Extract<typeof b.events[number], { type: 'CityRazed' }>;
      // Both sides read the sack, camp included; only the Celts, who see the land, have the camp on their map.
      // It was P1's last city, so the Celts' own report alone marks it as the blow that knocked them out.
      expect(b.events_by_player![0]).toContainEqual({ ...razed, decisive: [1] });
      expect(b.events_by_player![1]).toContainEqual(razed);
      expect(core.view(0).barbarian_camps!.map((c) => c.pos)).toEqual([razed.camp]);
      expect(core.view(1).barbarian_camps ?? []).toEqual([]);
      return { core, events: b.events, razed, captured };
    }

    it('changes no technology: the victim keeps its own and the Celts gain none', () => {
      const s = fixture('Celts', 'Mongols');
      s.players[1].techs = ['Irrigation', 'Masonry', 'Currency', 'Mathematics'];
      s.players[0].techs = ['Irrigation'];
      const { events, razed, core } = sack(s);
      expect(razed).not.toHaveProperty('tech');
      expect(events.some((e) => e.type === 'TechResearched')).toBe(false);
      expect(core.view(0).research.known.filter((t) => TECHS.includes(t))).toEqual(['Irrigation']);
    });

    it('carries off exactly 60 Gold per population, whatever the victim holds', () => {
      const s = fixture('Celts', 'Mongols');
      const { razed, captured } = sack(s);
      expect(razed.sack_gold).toBe(60 * captured.population);
    });

    it('raises a Celtic warband camp within three tiles of the ruins, in the report and on the map', () => {
      const s = fixture('Celts', 'Mongols');
      const { razed, core, events, captured } = sack(s);
      expect(razed.camp).toBeDefined();
      expect(distance(razed.camp!, captured.pos)).toBeLessThanOrEqual(3);
      expect(events.some((e) => e.type === 'BarbarianCampSpawned')).toBe(true);
      expect(core.view(0).barbarian_camps?.some((c) => c.pos.q === razed.camp!.q && c.pos.r === razed.camp!.r)).toBe(true);
    });

    it('prefers the land of a Celtic city that has no camp yet', () => {
      const s = fixture('Celts', 'Mongols');
      const home = city(s, 0, 13, 10);
      const { razed } = sack(s, false);
      expect(razed.camp).toBeDefined();
      expect(s.tileCity[idxOf(s, razed.camp!)]).toBe(home.id);
    });

    it('creates the camp state even with barbarians off', () => {
      const s = fixture('Celts', 'Mongols');
      s.setup.barbarians = false;
      const { razed, core, events } = sack(s);
      expect(razed.camp).toBeDefined();
      expect(events.some((e) => e.type === 'BarbarianCampSpawned')).toBe(true);
      expect(core.view(0).barbarian_camps?.length).toBe(1);
    });
  });
});

describe.skipIf(!available)('Germany industry core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('converts city Production into recurring Gold or Science with ordinary unit movement', () => {
    const s = fixture('Germany', 'India');
    const c = city(s, 0, 4, 4);
    city(s, 1, 15, 15);
    spawnUnit(s, 0, 'Settler', fromOffset(5, 4), false);
    spawnUnit(s, 0, 'Scout', fromOffset(4, 5), false);
    const core = load(s);
    for (const u of core.view(0).units) expect(u.max_moves, u.kind).toBe(unitStatsFor('Germany', u.kind).moves);
    // Germany's rates: half of Production as Gold, a quarter as Science, rounded down.
    for (const [project, percent] of [['Gold', 50], ['Science', 25]] as const) {
      const orders: Record<number, Order[]> = { 0: [{ type: 'SetProduction', city: c.id, item: { kind: 'Project', project } }] };
      core.endTurn(orders);
      const { yields, production_cost, production_stored } = core.view(0).cities.find((x) => x.id === c.id)!.detail!;
      expect(production_cost).toBeNull();
      expect(production_stored).toBe(0);
      expectSums(yields);
      const line = yields.sources.find((src) => src.label.startsWith(`${project} project`))!;
      const key = project.toLowerCase() as 'gold' | 'science';
      expect(line.yields).toEqual({ food: 0, production: 0, gold: 0, science: 0, [key]: Math.floor(yields.total.production * percent / 100) });
    }
  });
});
