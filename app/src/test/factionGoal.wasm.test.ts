// Your own faction goal's progress for every faction, from an empty empire to one part-way through its goal.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { BuildingKind, Faction } from '../types';
import { fromOffset, neighbors, within } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { idxOf, refreshVision } from './fixtureEngine';
import { createState, makeStandardSetup, newBarbarians } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

function fixture(first: Faction) {
  const setup = makeStandardSetup('73531', first, first === 'Celts' ? 'Mongols' : 'Celts', 'A', 'B');
  setup.width = setup.height = 40;
  setup.players = setup.players.slice(0, 2).map((p, team) => ({ ...p, team, is_human: true }));
  const s = createState(setup);
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  s.terrain.fill('Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  return s;
}

function city(s: MState, owner: number, col: number, row: number, population: number, buildings: BuildingKind[], capital = false) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos: fromOffset(col, row),
    population, food: 0, prod: 0, producing: null, bought: null, buildings,
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: capital, foundedTurn: 1, resistance: 0,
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

/** Each goal's [value, target] for an empty empire and for one part-way there, and whether it can be lost. */
const FACTIONS: [Faction, [number, number], [number, number], boolean][] = [
  ['Switzerland', [60, 5000], [123, 5000], true], // counts its Gold
  ['India', [0, 1], [0, 1], false],
  ['Byzantium', [0, 1], [0, 1], true],
  ['Germany', [0, 4], [2, 4], true],
  ['Celts', [0, 1], [1, 3], true], // one camp per city
  ['Mongols', [0, 1], [0, 1], false],
  ['Sparta', [0, 3], [2, 3], false],
  ['Athens', [0, 1], [0, 1], false],
];

describe.skipIf(!available)('faction goal progress: core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  for (const [faction, atStart, partWay, live] of FACTIONS) {
    it(`${faction}: reports its progress for an empty empire and a part-way one`, () => {
      const s = fixture(faction);
      city(s, 1, 36, 36, 2, [], true);
      expect(load(s).view(0).faction_goal).toMatchObject({ value: atStart[0], target: atStart[1], live, done: false });
      // Part-way: cities with the buildings the goal asks about, spread out and walled where it matters.
      const all: BuildingKind[] = ['Granary', 'Workshop', 'Market', 'Library', 'Walls'];
      const own = fixture(faction);
      city(own, 1, 36, 36, 2, [], true);
      city(own, 0, 4, 4, 8, all, true);
      city(own, 0, 14, 4, 5, ['Granary', 'Market', 'Library', 'Walls']);
      city(own, 0, 4, 14, 5, ['Granary', 'Market']);
      const mine = own.cities.filter((c) => c.owner === 0);
      if (faction === 'Germany') for (const c of mine.slice(0, 2)) c.buildings.push('Forge');
      if (faction === 'Celts') {
        own.barbarians = newBarbarians();
        own.barbarians.camps.push({ id: 0, pos: neighbors(mine[0].pos)[0], founded_turn: 1, guard: null, scout: null, raiders: [], scout_report: null, raid: null, next_raid_turn: 99, next_spawn_turn: 99 });
        own.barbarians.next_camp_id = 1;
      }
      if (faction === 'Sparta') own.players[0].veteransRetired = 2;
      if (faction === 'Athens') own.players[0].techs = ['Philosophy'];
      own.players[0].gold = 123;
      const core = load(own);
      const part = core.view(0).faction_goal!;
      expect(part).toMatchObject({ value: partWay[0], target: partWay[1], live, done: false });
      expect(part.label.length).toBeGreaterThan(5);
      // A rival's progress is never in your view: only your own goal is.
      expect(core.view(1).faction_goal?.label).not.toBe(part.label);
    });
  }

  it('is null once the goal is done, and typed sources name what scored', () => {
    const s = fixture('India');
    city(s, 1, 36, 36, 2, [], true);
    s.players[0].goalRule = 'Swarm';
    s.players[0].factionGoalDone = true;
    s.players[0].greatWorkCompleted = 'GreatLibrary';
    const workTile = idxOf(s, fromOffset(36, 36));
    s.owner[workTile] = 0;
    s.landmark = Array(s.terrain.length).fill(null);
    s.landmark[workTile] = { building: 'GreatLibrary', city: 1, of: 0 };
    const core = load(s);
    expect(core.view(0).faction_goal ?? null).toBeNull();
    expect(core.view(0).players[0].vp_sources).toEqual([[{ kind: 'GreatWork', of: 0 }, 1], [{ kind: 'FactionGoal', of: 0 }, 2]]);
  });
});
