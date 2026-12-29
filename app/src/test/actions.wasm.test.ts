// One-time empire actions through the WASM boundary.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { RULES, TECHS, TECH_ERA, HORSE_MOUNTED, AZTEC_NO_HORSES } from '../data';
import type { Faction, GameAction, Order, TechId } from '../types';
import { distance, fromOffset, within } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { BARBARIAN, idxOf, refreshVision } from './fixtureEngine';
import { createState, makeStandardSetup, spawnUnit } from './fixtureEngine';
import { thresholdsFor } from '../promotion';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

function fixture(factions: Faction[]) {
  const setup = makeStandardSetup('90210', factions[0], factions[1], 'A', 'B');
  setup.width = setup.height = 24;
  setup.players = factions.map((faction, team) => ({ ...(setup.players[team % 2]), faction, name: `P${team}`, team, is_human: true }));
  const s = createState(setup);
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  s.terrain.fill('Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  // This action fixture deliberately replaces the generated world with plain land.
  s.wonder?.fill(null); s.wondersDiscovered = [];
  for (const relation of s.diplomacy?.relations ?? []) relation.state = 'Peace';
  return s;
}

/** A city whose territory matches its population: one grown tile per population above 1. */
function city(s: MState, owner: number, col: number, row: number, population = 2) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos: fromOffset(col, row),
    population, food: 3, prod: 0, producing: null, bought: null, buildings: [],
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: s.cities.every((x) => x.owner !== owner), foundedTurn: 1, resistance: 0,
  };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { const i = idxOf(s, h); s.owner[i] = owner; s.tileCity[i] = c.id; }
  for (const h of within(c.pos, 6)) {
    if (c.grownTiles.length >= population - 1) break;
    const i = idxOf(s, h);
    if (i < 0 || s.owner[i] >= 0) continue;
    s.owner[i] = owner; s.tileCity[i] = c.id; c.grownTiles.push(h); c.tilesClaimed++;
  }
  return c;
}

function pair(s: MState) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core;
}

const action = (a: GameAction): Order => ({ type: 'Action', action: a });
const messages = (core: WasmClient, player: number, orders: Order[]) => core.validate(player, orders).map((e) => e.message);
const GOAL_VP = { kind: 'FactionGoal', of: 0 };

const SWARM = RULES.swarmPopulation;
const RETIRE_LEVEL = RULES.spartaRetireLevel;

describe.skipIf(!available)('one-time actions core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  function aztecs() {
    const s = fixture(['Aztecs', 'Mongols']);
    city(s, 0, 4, 4, 22); city(s, 0, 12, 4, 22); city(s, 0, 4, 12, 9); city(s, 0, 12, 12, 1);
    city(s, 1, 20, 20, 3);
    return s;
  }

  it('previews the New Fire city by city, tiles included', () => {
    const core = pair(aztecs());
    const view = core.view(0).actions!.swarm!;
    expect(view.blocker).toBeNull();
    expect(view.cities.reduce((n, c) => n + c.lost, 0)).toBe(SWARM);
    // One tile goes with each population lost, and every city keeps at least 1 population.
    for (const c of view.cities) { expect(c.tiles).toHaveLength(c.lost); expect(c.population).toBeGreaterThanOrEqual(1); }
    expect(core.view(0).faction_goal).toMatchObject({ value: SWARM, target: SWARM, done: false, live: false });
    expect(core.view(1).actions).toEqual({ swarm: null, sakoku: null, broadcast: null, free_techs: null, retire: null, wild: null });
  });

  it('explains why the New Fire is not available', () => {
    const s = fixture(['Aztecs', 'Mongols']);
    // Two equal cities that together can spare one population short of the offering.
    const size = Math.floor(SWARM / 2);
    city(s, 0, 4, 4, size); city(s, 0, 12, 4, size); city(s, 1, 20, 20, 3);
    const core = pair(s);
    const blocker = core.view(0).actions!.swarm!.blocker;
    expect(blocker).toContain(`can spare ${2 * (size - 1)}`);
    const order = [action({ action: 'Swarm' })];
    expect(messages(core, 0, order)).toEqual([blocker]);
    expect(messages(core, 1, order)).toEqual([expect.stringContaining('goal is the New Fire')]);
    expect(messages(core, 0, [...order, ...order])).toEqual([blocker, 'That action is already ordered this turn']);
  });

  it('resolves the New Fire as previewed: population, territory, goal and report', () => {
    const s = aztecs(), core = pair(s);
    const orders: Record<number, Order[]> = { 0: [action({ action: 'Swarm' })] };
    expect(core.validate(0, orders[0])).toEqual([]);
    const preview = core.view(0).actions!.swarm!.cities;
    const b = core.endTurn(orders);
    const swarm = b.events.find((e) => e.type === 'SwarmUnleashed');
    expect(swarm).toBeTruthy();
    expect(b.events.filter((e) => e.type === 'TileReleased')).toHaveLength(SWARM);
    const cv = core.view(0);
    for (const c of preview) {
      expect(cv.cities.find((x) => x.id === c.city)!.population).toBe(c.population);
      for (const h of c.tiles) expect(cv.tiles[idxOf(s, h)].owner, `${h.q},${h.r}`).toBeNull();
    }
    expect(cv.players[0].vp_sources).toEqual([[GOAL_VP, 2]]);
    expect(cv.faction_goal ?? null).toBeNull();
    expect(cv.actions!.swarm ?? null).toBeNull();
    // Permanent: it stays after the cities regrow.
    for (let i = 0; i < 3; i++) core.endTurn({});
    expect(core.view(0).players[0].faction_goal_done).toBe(true);
  });

  it('lists all five horse cards as unavailable and rejects production, queue and purchase', () => {
    const s = aztecs(); s.players[0].techs = [...TECHS];
    const core = pair(s), home = core.view(0).cities.find((c) => c.owner === 0)!;
    for (const unit of HORSE_MOUNTED) {
      const item = { kind: 'Unit' as const, unit };
      expect(home.detail!.unavailable.find((o) => o.item.kind === 'Unit' && o.item.unit === unit)?.reason).toBe(AZTEC_NO_HORSES);
      for (const order of [
        { type: 'SetProduction', city: home.id, item },
        { type: 'SetProductionQueue', city: home.id, queue: [item] },
        { type: 'BuyItem', city: home.id, item },
      ] as Order[]) expect(core.validate(0, [order])[0].message).toContain(AZTEC_NO_HORSES);
    }
    expect(core.view(0).players[0].faction).toBe('Aztecs');
    const restored = makeCore(); restored.load(core.save());
    expect(restored.view(0).actions?.swarm?.population).toBe(SWARM);
  });

  function signal(rival: Faction[] = ['Celts']) {
    const s = fixture(['Athens', ...rival] as Faction[]);
    city(s, 0, 4, 4, 3);
    rival.forEach((_, i) => city(s, i + 1, 18, 4 + 6 * i, 3));
    return s;
  }

  it('broadcasts to every rival outside the team and persists the prompt', () => {
    const s = signal(['Celts', 'Mongols']);
    s.players[2].team = 1; // the two rivals share a team: both still receive
    s.setup.players[2].team = 1;
    const core = pair(s);
    const view = core.view(0).actions!.broadcast!;
    expect(view.blocker).toBeNull();
    expect(view.receivers).toEqual([1, 2]);
    const orders: Record<number, Order[]> = { 0: [action({ action: 'Broadcast' })] };
    const b = core.endTurn(orders);
    expect(b.events.find((e) => e.type === 'SignalBroadcast')).toMatchObject({ from: 0, receivers: [1, 2], techs_each: 3 });
    expect(b.events.find((e) => e.type === 'FactionGoalCompleted')).toMatchObject({ player: 0, faction: 'Athens' });
    for (const me of [1, 2]) {
      const prompt = core.view(me).actions!.free_techs!;
      expect(prompt).toMatchObject({ pending: 3, from: 0 });
      // Neither rival knows anything yet, so every Ancient technology is on offer.
      expect(prompt.choices).toEqual(TECHS.filter((t) => TECH_ERA[t] === 0));
    }
    expect(core.view(0).actions).toEqual({ swarm: null, sakoku: null, broadcast: null, free_techs: null, retire: null, wild: null });
    // Nothing is chosen for a human, however many turns pass.
    for (let i = 0; i < 3; i++) core.endTurn({});
    expect(core.view(1).actions!.free_techs!.pending).toBe(3);
  });

  it('validates and spends the free technology choice', () => {
    const core = pair(signal());
    core.endTurn({ 0: [action({ action: 'Broadcast' })] });
    const open = core.view(1).actions!.free_techs!.choices;
    expect(open.length).toBeGreaterThan(1);
    const first = open[0];
    // Free picks come only from the receiver's current era: a later-era tech is refused.
    const follower = TECHS.find((t) => TECH_ERA[t] > core.view(1).research.era);
    expect(follower).toBeTruthy();
    const choose = (techs: TechId[]) => [action({ action: 'ChooseFreeTechs', techs })];
    const refused: [TechId[], string][] = [
      [[], 'Choose at least one technology'],
      [[follower!], `${follower} requires`],
      [[first, first], `${first} is chosen more than once`],
      [[first, follower!, open[1], open[open.length - 1]], 'You can choose at most 3 free technologies'],
    ];
    for (const [techs, why] of refused) expect(messages(core, 1, choose(techs))).toEqual([expect.stringContaining(why)]);
    const second = open[1];
    expect(core.validate(1, choose([first, second]))).toEqual([]);
    expect(core.validate(0, choose([first]))[0].message).toContain('no free technologies');
    const orders: Record<number, Order[]> = { 1: choose([first, second]) };
    const b = core.endTurn(orders);
    expect(b.events.find((e) => e.type === 'FreeTechsChosen')).toMatchObject({ player: 1, from: 0, techs: [first, second] });
    const cv = core.view(1);
    expect(cv.research.known.filter((t) => TECHS.includes(t))).toEqual([first, second]);
    expect(cv.actions!.free_techs!.pending).toBe(1);
    for (const t of [first, second]) expect(cv.actions!.free_techs!.choices).not.toContain(t);
    expect(messages(core, 1, choose([first]))).toEqual([expect.stringContaining('already')]);
    // Spending the last one clears the prompt.
    const next = core.view(1).actions!.free_techs!.choices[0];
    core.endTurn({ 1: choose([next]) });
    expect(core.view(1).actions!.free_techs ?? null).toBeNull();
  });

  /** An Sparta with an Agoge city, a plain city, and soldiers of the given promotion levels standing in the shrine city (a level-5 one in the plain city). */
  function sparta(levels: number[]) {
    const s = fixture(['Sparta', 'Mongols']);
    const agoge = city(s, 0, 4, 4, 3), plain = city(s, 0, 12, 4, 3);
    agoge.buildings.push('Agoge');
    city(s, 1, 20, 20, 3);
    const xp = (level: number) => (level ? thresholdsFor('Sparta')[level - 1] : 0);
    const ids = levels.map((level) => { const u = spawnUnit(s, 0, 'Spearman', agoge.pos, false); u.xp = xp(level); return u.id; });
    const away = spawnUnit(s, 0, 'Spearman', plain.pos, false); away.xp = xp(5);
    const scout = spawnUnit(s, 0, 'Scout', agoge.pos, false);
    return { s, agoge, plain, ids, away: away.id, scout: scout.id };
  }
  const retire = (unit: number) => action({ action: 'RetireVeteran', unit });

  it('previews Sparta retirement: shrines, veterans and why not', () => {
    const { s, agoge, ids, away } = sparta([RETIRE_LEVEL, RETIRE_LEVEL + 2, RETIRE_LEVEL - 1]);
    const core = pair(s);
    const view = core.view(0).actions!.retire!;
    expect(view).toMatchObject({ retired: 0, target: 3, level: RETIRE_LEVEL, shrines: [agoge.id] });
    expect(view.veterans.map((v) => [v.unit, v.blocker === null])).toEqual([[ids[0], true], [ids[1], true], [away, false]]);
    expect(view.veterans.map((v) => v.level)).toEqual([RETIRE_LEVEL, RETIRE_LEVEL + 2, 5]);
    expect(view.veterans[2].blocker).toContain('no Agoge');
    expect(core.view(0).faction_goal).toMatchObject({ value: 0, target: 3, label: '0 of 3 veterans retired', live: false });
    expect(core.view(1).actions!.retire ?? null).toBeNull();
  });

  it('validates retirement', () => {
    const { s, ids, away, scout } = sparta([RETIRE_LEVEL, RETIRE_LEVEL + 1, RETIRE_LEVEL + 2, RETIRE_LEVEL, RETIRE_LEVEL - 1]);
    const core = pair(s);
    const cases: [Order[], string[]][] = [
      [[retire(ids[0])], []],
      [[retire(ids[4])], [`promotion level ${RETIRE_LEVEL}`]],
      [[retire(away)], ['no Agoge']],
      [[retire(scout)], ['Only soldiers retire']],
      [[retire(9999)], ['That unit is not yours']],
      [[retire(ids[0]), retire(ids[0])], ['already ordered this turn']],
      [ids.slice(0, 3).map(retire), []],
      [ids.slice(0, 4).map(retire), ['already covered']],
    ];
    for (const [orders, why] of cases) expect(messages(core, 0, orders)).toEqual(why.map((w) => expect.stringContaining(w)));
    expect(core.validate(1, [retire(ids[0])])[0].message).toContain('Only Sparta');
  });

  it('retires three veterans: units, events, progress and the permanent goal', () => {
    const { s, ids, away, scout } = sparta([4, 5, 6, 4]);
    const core = pair(s);
    const first: Record<number, Order[]> = { 0: [retire(ids[0]), retire(ids[1])] };
    const b1 = core.endTurn(first);
    expect(b1.events.filter((e) => e.type === 'VeteranRetired')).toHaveLength(2);
    let cv = core.view(0);
    // Only the two retired veterans leave.
    expect(cv.units.map((u) => u.id)).toEqual([ids[2], ids[3], away, scout]);
    expect(cv.actions!.retire).toMatchObject({ retired: 2, target: 3 });
    expect(cv.actions!.retire!.veterans.map((v) => v.unit)).toEqual([ids[2], ids[3], away]);
    expect(cv.faction_goal).toMatchObject({ value: 2, target: 3, done: false });
    const second: Record<number, Order[]> = { 0: [retire(ids[2])] };
    const b2 = core.endTurn(second);
    expect(b2.events.find((e) => e.type === 'FactionGoalCompleted')).toMatchObject({ player: 0, faction: 'Sparta' });
    cv = core.view(0);
    expect(cv.players[0].vp_sources).toEqual([[GOAL_VP, 2]]);
    expect(cv.faction_goal ?? null).toBeNull();
    expect(cv.actions!.retire ?? null).toBeNull();
    expect(messages(core, 0, [retire(ids[3])])).toEqual([expect.stringContaining('already complete')]);
  });

  /** A Celts with two cities that own territory to radius 3, and a rival. `barbarians` off by default. */
  function celts(barbarians: boolean) {
    const s = fixture(['Celts', 'Mongols']);
    const cities = [city(s, 0, 5, 5, 3), city(s, 0, 15, 5, 3)];
    city(s, 1, 20, 20, 3);
    for (const c of cities) for (const h of within(c.pos, 3)) { const i = idxOf(s, h); if (s.owner[i] < 0 || s.tileCity[i] === c.id) { s.owner[i] = 0; s.tileCity[i] = c.id; } }
    s.setup.barbarians = barbarians;
    if (barbarians) s.barbarians = { camps: [], next_camp_id: 0, last_camp_turn: 0, known: {} }; else delete s.barbarians;
    return { s, cities };
  }
  const call = () => action({ action: 'CallTheWild' });

  for (const barbarians of [false, true]) {
    it(`calls the warbands with barbarians ${barbarians ? 'on' : 'off'}: camps, guards, events and the live goal`, () => {
      const { s, cities } = celts(barbarians);
      const core = pair(s);
      const w = core.view(0).actions!.wild!;
      expect(w).toMatchObject({ blocker: null, with_camp: 0, cities: 2 });
      expect(w.sites.map((x) => x.city)).toEqual(cities.map((c) => c.id));
      expect(core.view(1).actions!.wild ?? null).toBeNull();
      expect(messages(core, 0, [call()])).toEqual([]);
      expect(messages(core, 0, [call(), call()])).toEqual(['That action is already ordered this turn']);
      expect(messages(core, 1, [call()])).toEqual([expect.stringContaining('Only the Celts')]);
      const orders: Record<number, Order[]> = { 0: [call()] };
      const b = core.endTurn(orders);
      expect(b.events.find((e) => e.type === 'WildCalled')).toMatchObject({ player: 0, camps: 2 });
      expect(b.events.find((e) => e.type === 'FactionGoalCompleted')).toMatchObject({ player: 0, faction: 'Celts' });
      const cv = core.view(0);
      // The camps rise on the previewed sites, each with a guard on it and a scout beside it.
      const sites = w.sites.map((x) => x.at);
      expect(cv.barbarian_camps!.map((c) => c.pos)).toEqual(sites);
      expect(cv.units.every((u) => u.owner === BARBARIAN)).toBe(true);
      expect(cv.units.filter((u) => u.kind === 'Spearman').map((u) => u.pos)).toEqual(sites);
      expect(cv.units.filter((u) => u.kind === 'Scout').map((u, i) => distance(u.pos, sites[i]))).toEqual([1, 1]);
      expect(cv.faction_goal).toMatchObject({ value: 2, target: 2, live: true, done: true });
      expect(cv.players[0].vp_sources).toEqual([[GOAL_VP, 2]]);
      expect(cv.actions!.wild).toMatchObject({ with_camp: 2, sites: [], blocker: expect.stringContaining('again in') });
      // Natural camps never join them with barbarians off; borders never disperse them.
      for (let i = 0; i < 4; i++) core.endTurn({});
      expect(core.view(0).barbarian_camps!.map((c) => c.pos)).toEqual(sites);
      expect(core.view(0).faction_goal).toMatchObject({ value: 2, done: true });
    });
  }

  it('resolves rite camps and natural barbarians with the same unit rules', () => {
    const { s, cities } = celts(true);
    const campAt = fromOffset(5, 8);
    const guard = spawnUnit(s, BARBARIAN, 'Spearman', campAt, false);
    const raider = spawnUnit(s, BARBARIAN, 'Spearman', fromOffset(6, 7), false);
    s.barbarians!.camps.push({ id: 0, pos: campAt, founded_turn: 1, guard: guard.id, scout: null, raiders: [raider.id], scout_report: null, raid: null, next_raid_turn: 0, next_spawn_turn: 99, rite: 0 });
    s.barbarians!.next_camp_id = 1;
    const natural = spawnUnit(s, BARBARIAN, 'Spearman', fromOffset(3, 5), false);
    const rival = spawnUnit(s, 1, 'Spearman', fromOffset(4, 6), false);
    expect(s.tileCity[idxOf(s, campAt)]).toBe(cities[0].id);
    const core = pair(s);
    const b = core.endTurn({});
    expect(b.events.some((e) => e.type === 'Battle')).toBe(false);
    const units = core.view(0).units, pos = (id: number) => units.find((u) => u.id === id)!.pos;
    for (const id of [guard.id, raider.id, natural.id, rival.id]) expect(units.find((u) => u.id === id)?.hp).toBe(100);
    // The guard holds the camp; the raider and the natural barbarian both roam.
    expect(pos(guard.id)).toEqual(campAt);
    for (const u of [raider, natural]) expect(pos(u.id)).not.toEqual(u.pos);
  });

  it('pays nothing for clearing a camp the rite raised, and the goal follows a cleared camp', () => {
    const { s, cities } = celts(true);
    // Two rite camps (one per city), standing in the territory they were raised for.
    const spots = [fromOffset(5, 8), fromOffset(15, 8)];
    for (const [i, at] of spots.entries()) {
      s.barbarians!.camps.push({ id: i, pos: at, founded_turn: 1, guard: null, scout: null, raiders: [], scout_report: null, raid: null, next_raid_turn: 0, next_spawn_turn: 99, rite: 0 });
      expect(s.tileCity[idxOf(s, at)]).toBe(cities[i].id);
    }
    s.barbarians!.next_camp_id = 2;
    spawnUnit(s, 0, 'Spearman', spots[0], false);
    spawnUnit(s, 1, 'Spearman', spots[1], false);
    const core = pair(s);
    expect(core.view(0).faction_goal).toMatchObject({ value: 2, target: 2 });
    const goldBefore = core.view(0).economy.gold, rivalBefore = core.view(1).economy.gold;
    const b = core.endTurn({});
    const cleared = b.events.filter((e) => e.type === 'BarbarianCampCleared') as { by: number; gold: number }[];
    expect(cleared.map((e) => [e.by, e.gold > 0])).toEqual([[0, false], [1, true]]);
    expect(core.view(1).economy.gold).toBeGreaterThan(rivalBefore);
    expect(core.view(0).economy.gold - goldBefore).toBeLessThan(cleared[1].gold);
    expect(core.view(0).barbarian_camps ?? []).toEqual([]);
    expect(core.view(0).faction_goal).toMatchObject({ value: 0, done: false });
    // With the camps gone, both cities can be called for again.
    expect(core.view(0).actions!.wild).toMatchObject({ blocker: null, with_camp: 0 });
    expect(core.view(0).actions!.wild!.sites.map((x) => x.city)).toEqual(cities.map((c) => c.id));
  });
});
