/** Test-only editable saves. Every initial map and every resolved turn comes from Rust WASM. */
import { Game, initSync, explore_step, mission_trees } from '../wasm-pkg/legatum.js';
import { WasmClient } from '../wasmClient';
import { FACTIONS, FIRST_GROWTH, GROWTH_BASE, GROWTH_PER_POP, unitStatsFor } from '../data';
import { hexAt, tileIndex } from '../hex';
import { missionTree } from '../missions/catalog';
import type { Faction, GameSetup, Hex, UnitKind, PlayerView, Order, TurnResult, OrderError, AttackMode, BattleForecast, CityAssaultForecast, AlongsideAttack, AssaultMovement, ProductionItem, CityYields, BuildingKind } from '../types';
import type { MCity, MPlayer, MState, MUnit } from './fixtureState';
import { coreFixture } from './coreFixture';

export const BARBARIAN = 255;
export const ROAD_NODE = 64;
export const IDLE_PRODUCTION_CAP = 60;
export const NOT_MET = "You haven't met this empire yet: offers need contact first (see one of their units, cities or borders)";
// Playwright also builds fixtures in Node. Browser fixtures use the WASM instance
// initialized by app startup; keep Node-only modules out of Vite's browser graph.
if (typeof window === 'undefined') {
  const MODULE_KEY = Symbol.for('legatum.test.wasmModule');
  const g = globalThis as Record<symbol, WebAssembly.Module | undefined>;
  let mod = g[MODULE_KEY];
  if (!mod) {
    const { readFileSync } = await import('node:fs');
    const { resolve } = await import('node:path');
    mod = new WebAssembly.Module(readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')));
    g[MODULE_KEY] = mod;
  }
  initSync({ module: mod });
  // The missions' words, for a spec that builds its cards in Node.
  (globalThis as { __legatumMissionTrees?: () => string }).__legatumMissionTrees ??= mission_trees;
}
const engine = () => Game;

export function makeStandardSetup(seed: string, f1: Faction, f2: Faction, n1: string, n2: string): GameSetup {
  const setup = JSON.parse(engine().standard_setup(seed, f1, f2, n1, n2)) as GameSetup;
  return setup;
}

/** Reads a save. A whole number too large for JavaScript is kept as its digits; `coreFixture` writes them back. */
export const parseSave = (save: string): Record<string, any> => JSON.parse(save, ((_: string, v: unknown, at?: { source: string }) =>
  typeof v === 'number' && !Number.isSafeInteger(v) && at ? { fixture_u64: at.source } : v) as (key: string, value: unknown) => unknown);

/** The core's bitset as one 0 or 1 a tile. An ally's sight fills an empire's memory of a tile without exploring it, so memory can't stand in for this. */
const bits = ({ len, words }: { len: number; words: (number | { fixture_u64: string })[] }): number[] => {
  const exact = words.map((w) => BigInt(typeof w === 'number' ? w : w.fixture_u64));
  return Array.from({ length: len }, (_, i) => Number(exact[Math.floor(i / 64)] >> BigInt(i % 64) & 1n));
};

/** Project an actual core save into the small editable fixture shape. What the fixture doesn't name goes along
 *  unchanged (each `...rest` below), so an edit never drops part of the game. Only the replay archive stays behind:
 *  the core refuses one that no longer matches the edited game. */
export function stateFromCore(save: string): MState {
  const { archive: _, map, players: rawPlayers, units: rawUnits, cities: rawCities, ...raw } = parseSave(save);
  const width: number = map.width, height: number = map.height;
  const tiles: any[] = map.tiles;
  const units: MUnit[] = Object.values(rawUnits).map(({ moves_left, ...u }: any) => ({
    ...u, moves: moves_left, fresh: false, path: u.path ?? [],
  }));
  const cities: MCity[] = Object.values(rawCities).map(({ food_stored, production_stored, production_queue, production_banked, production_queue_notified,
    last_purchase_turn, last_attacked_turn, grown_tiles, tiles_claimed, is_capital, original_capital, founded_turn, walls_level, ...rest }: any) => ({
    ...rest, food: food_stored, prod: production_stored, productionQueue: production_queue,
    productionBanked: production_banked, productionQueueNotified: production_queue_notified,
    lastPurchaseTurn: last_purchase_turn, lastAttackedTurn: last_attacked_turn,
    grownTiles: grown_tiles, tilesClaimed: tiles_claimed, isCapital: is_capital, originalCapital: original_capital,
    foundedTurn: founded_turn, wallsLevel: walls_level,
  }));
  const players: MPlayer[] = rawPlayers.map(({ tile_memory: _memory, explored, is_human, science_stored, researching, settlers_trained, military_purchases, faction_goal_done,
    hall_city, diwan_city, colonia_city, tomb_work, tomb_turns, tomb_city, free_techs_pending, free_techs_from, cities_bought, veterans_retired, science_history, ...rest }: any) => ({
    ...rest, isHuman: is_human, science: science_stored, research: researching,
    research_queue: rest.research_queue ?? [], settlersTrained: settlers_trained,
    militaryPurchases: military_purchases, factionGoalDone: faction_goal_done,
    hallCity: hall_city, diwanCity: diwan_city, coloniaCity: colonia_city,
    tombWork: tomb_work, tombTurns: tomb_turns, tombCity: tomb_city, freeTechsPending: free_techs_pending,
    freeTechsFrom: free_techs_from, citiesBought: cities_bought, veteransRetired: veterans_retired,
    scienceHistory: science_history ?? [],
    explored: bits(explored),
    aggressive: !is_human, start: cities.find((c) => c.owner === rest.id && c.isCapital)?.pos ?? { q: 0, r: 0 },
    citiesNamed: 0,
  }));
  const knownOwner: Record<string, number[]> = {};
  const knownTerrain: Record<string, number[]> = {};
  const knownRuins: Record<string, number[]> = {};
  const knownImproved: Record<string, number[]> = {};
  const knownCities: NonNullable<MState['knownCities']> = {};
  const knownRest: NonNullable<MState['knownRest']> = {};
  for (const p of players) {
    const memory = rawPlayers[p.id].tile_memory as any[];
    knownRest[p.team] = memory.map((t) => { if (!t) return null; const { owner: _o, ruin: _r, improved: _i, city: _c, ...rest } = t; return rest; });
    knownCities[p.team] = Object.fromEntries(memory.flatMap((t, i) => {
      if (!t?.city) return [];
      const { walls, walls_level, is_capital, ...c } = t.city;
      return [[c.id, { ...c, pos: hexAt(i, width), buildings: walls ? ['Walls'] : [], wallsLevel: walls_level, isCapital: is_capital }]];
    }));
    knownOwner[p.team] = memory.map((t) => t?.owner ?? -1);
    knownTerrain[p.team] = memory.map((t) => t ? 1 : 0);
    knownRuins[p.team] = memory.map((t) => t?.ruin ? 1 : 0);
    knownImproved[p.team] = memory.map((t) => t?.improved ? 1 : 0);
  }
  const { setup: _s, turn: _t, world_age: _w, save_version: _v, next_unit_id: _u, next_city_id: _n, wonders_discovered, diplomacy: _d, barbarians: _b,
    winner: _x, finished: _f, vp_holds: _h, fought: _g, era_firsts: _e, ...rest } = raw;
  const { width: _mw, height: _mh, tiles: _mt, road_hub: _mr, roaded: _md, ...mapRest } = map;
  return {
    version: 2, rest, mapRest, setup: raw.setup, turn: raw.turn, world_age: raw.world_age, width, height,
    terrain: tiles.map((t) => t.terrain), ruin: tiles.map((t) => t.ruin ? 1 : 0),
    wonder: tiles.map((t) => t.wonder ?? null), landmark: tiles.map((t) => t.landmark ?? null), resource: tiles.map((t) => t.resource ?? null),
    improved: tiles.map((t) => t.improved ? 1 : 0), road: tiles.map((t) => t.road ?? 0),
    roadHub: map.road_hub, roaded: map.roaded,
    land: tiles.map(({ terrain: _t, ruin: _r, wonder: _w, landmark: _l, resource: _s, improved: _i, road: _d, owner: _o, city: _c, ...land }) => land),
    wondersDiscovered: (wonders_discovered as Hex[] | undefined)?.map((h) => tileIndex(h, width, height)),
    owner: tiles.map((t) => t.owner ?? -1), tileCity: tiles.map((t) => t.city ?? -1),
    players, cities, units, nextUnitId: raw.next_unit_id, nextCityId: raw.next_city_id,
    knownOwner, knownTerrain, knownRuins, knownImproved, knownCities, knownRest,
    diplomacy: raw.diplomacy, barbarians: raw.barbarians,
    winner: raw.winner, finished: raw.finished, vpHolds: raw.vp_holds, fought: raw.fought, eraFirsts: raw.era_firsts,
  };
}

export function createState(setup: GameSetup): MState {
  const game = new (engine())(JSON.stringify(setup));
  try { return stateFromCore(game.save()); } finally { game.free(); }
}

export const newBarbarians = (): NonNullable<MState['barbarians']> => ({ camps: [], next_camp_id: 0, last_camp_turn: 0, known: {} });
export function newDiplomacy(teams: number[]): MState['diplomacy'] {
  const setup = makeStandardSetup('1', 'Athens', 'India', 'A', 'B');
  setup.players = teams.map((team, id) => ({ ...setup.players[id % setup.players.length], name: `P${id}`, team }));
  return createState(setup).diplomacy;
}

/** Makes the whole map one terrain for an invented scene, with nothing left of the world that was generated there: no rivers or improvements,
 *  no memory of its cities, and no record of cities founded before (an empire's first city ever is its original capital). */
export function blankMap(s: MState, terrain: MState['terrain'][number]): void {
  s.terrain.fill(terrain);
  s.land = []; s.improved?.fill(0);
  s.knownRest = {}; s.knownImproved = {}; s.knownCities = {};
  delete s.rest?.history;
}

export const idxOf = (s: MState, h: Hex): number => tileIndex(h, s.width, s.height);
export const growthThreshold = (city: MCity | number): number => {
  const pop = typeof city === 'number' ? city : city.population;
  return pop <= 1 ? FIRST_GROWTH : GROWTH_BASE + GROWTH_PER_POP * (pop - 1);
};
export function spawnUnit(s: MState, owner: number, kind: UnitKind, pos: Hex, fresh: boolean): MUnit {
  const stats = unitStatsFor(s.players[owner]?.faction ?? FACTIONS[0], kind);
  const u: MUnit = { id: ++s.nextUnitId, owner, kind, pos: { ...pos }, hp: 100,
    moves: fresh ? 0 : stats.moves, goto: null, fortify: 0, acted: false, fresh,
    ...(s.players[owner]?.faction === 'Sparta' && stats.military ? { xp: 16 } : {}) };
  s.units.push(u);
  return u;
}
/** A population-1 city that only keeps `owner` alive: an empire with no city is eliminated at turn
 *  end even if it still has Settlers. Put it far from the scene. It is the empire's original capital
 *  (so a rival's lone capital doesn't win the capitals victory at once) but not its seat
 *  (`isCapital`), which stays free for the scene's own cities. Ids follow core: it takes
 *  `nextCityId + 1`. */
export function keepAliveCity(s: MState, owner: number, pos: Hex): MCity {
  s.nextCityId += 1;
  const c: MCity = { id: s.nextCityId, owner, founder: owner, name: `Keep ${owner}`, pos: { ...pos }, population: 1, food: 0, prod: 0,
    producing: null, bought: null, buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: false, originalCapital: true,
    foundedTurn: 1, resistance: 0 };
  s.cities.push(c); s.owner[idxOf(s, pos)] = owner; s.tileCity[idxOf(s, pos)] = c.id;
  return c;
}
export function meetAll(s: MState): void {
  const teams = [...new Set(s.players.map((p) => p.team))].sort((a, b) => a - b);
  if (s.diplomacy) s.diplomacy.contacts = teams.flatMap((a, i) => teams.slice(i + 1).map((b): [number, number] => [a, b]));
}

/** Load one arranged state through the editable fixture and the raw WASM save paths. */
export function loadFixturePair(s: MState, makeCore: () => WasmClient) {
  refreshVision(s);
  const fixtureClient = new FixtureClient();
  fixtureClient.load(JSON.stringify(s));
  const core = makeCore();
  core.load(coreFixture(s));
  return { fixtureClient, core };
}

/** Resolve an arranged scene in Rust; callers may copy only the derived field they need. */
/** Opens the Age of the mission with this save key, as when an empire has entered it. */
const openAge = (s: MState, key: number) => { s.world_age = Math.max(s.world_age ?? 1, Math.ceil(key / 2) + 1); };
/** Puts the mission of `player`'s people that asks for this deed under way in `cityId` (its first city). */
function beginMission(s: MState, player: number, asks: 'great_deed' | 'wonder', cityId?: number): void {
  const p = s.players[player]!, text = missionTree(p.faction)?.missions.find((m) => m[asks] !== undefined);
  const city = s.cities.find((c) => c.owner === player && (cityId === undefined || c.id === cityId));
  if (!text || !city) throw new Error(`${p.faction} has no such mission to begin`);
  const key = (text.chapter - 1) * 2 + text.route;
  openAge(s, key);
  p.missions = { ...p.missions, [key]: { city: city.id, city_name: city.name, started: s.turn, base_population: city.population, base_gold: p.gold, active: true, counts: Array<number>(text.deeds.length).fill(0) } };
}
/** So the people's great deed can be done. */
export const beginGreatDeed = (s: MState, player: number, cityId?: number): void => beginMission(s, player, 'great_deed', cityId);
/** So the city can build a world wonder: any, but Egypt's mission asks for the Suez Canal and the Mongols' for the Grand Canal. */
export const beginWonder = (s: MState, player: number, cityId?: number): void => beginMission(s, player, 'wonder', cityId);
/** Gives `player` `n` VP from early missions, which nobody can take away. */
export function scoreMissions(s: MState, player: number, n: number): void {
  const p = s.players[player]!, city = s.cities.find((c) => c.owner === player), missions = { ...p.missions };
  let left = n;
  for (let key = 1; left > 0; key++) {
    if (missions[key]) continue;
    openAge(s, key);
    missions[key] = { city: city?.id ?? 0, city_name: city?.name ?? '', started: 1, base_population: 1, done: 1, scoring: true, counts: [] };
    left--;
  }
  p.missions = missions;
}

export function resolveFixture(s: MState, orders: Record<number, Order[]> = {}): MState {
  const client = new FixtureClient();
  client.load(coreFixture(s));
  client.endTurn(orders);
  return client.debugState();
}
export function viewFromFixture(s: MState, player: number): PlayerView {
  const client = new FixtureClient();
  client.load(coreFixture(s));
  return client.view(player);
}
export const buildView = viewFromFixture;
export function cityYields(s: MState, c: MCity, item?: ProductionItem): CityYields {
  const city = s.cities.find((x) => x.id === c.id);
  const prior = city?.producing;
  if (city && item) city.producing = item;
  try { return viewFromFixture(s, c.owner).cities.find((x) => x.id === c.id)!.detail!.yields; }
  finally { if (city && item) city.producing = prior!; }
}
export const productionCost = (s: MState, owner: number, item: ProductionItem): number =>
  engine().production_cost(coreFixture(s), owner, JSON.stringify(item));
export function buyCost(s: MState, c: MCity, item: ProductionItem | null = c.producing): number | null {
  if (!item) return null;
  const d = viewFromFixture(s, c.owner).cities.find((x) => x.id === c.id)!.detail!;
  return d.options.find((o) => JSON.stringify(o.item) === JSON.stringify(item))?.buy_cost ?? d.buy_cost;
}
export function canProduce(s: MState, c: MCity, item: ProductionItem): boolean {
  return viewFromFixture(s, c.owner).cities.find((x) => x.id === c.id)!.detail!.options
    .some((o) => JSON.stringify(o.item) === JSON.stringify(item));
}
export function buildingBlocker(s: MState, c: MCity, building: BuildingKind, _starting = true): string | null {
  const item = { kind: 'Building', building } as const;
  const view = viewFromFixture(s, c.owner);
  const d = view.cities.find((x) => x.id === c.id)!.detail!;
  return d.unavailable.find((o) => JSON.stringify(o.item) === JSON.stringify(item))?.reason
    ?? view.great_works?.find((g) => g.building === building && g.city === c.id)?.blocker ?? null;
}
export const swissInterest = (s: MState, owner: number): number =>
  viewFromFixture(s, owner).economy.gold_per_turn.parts.find(([label]) => label === 'Switzerland: interest')?.[1] ?? 0;
export const upkeepBreakdown = (s: MState, owner: number) => viewFromFixture(s, owner).economy.upkeep_breakdown!;
export const upgradeCost = (s: MState, u: MUnit): number | null =>
  viewFromFixture(s, u.owner).units.find((x) => x.id === u.id)?.upgrade_cost ?? null;
export const developmentForecast = (s: MState, owner: number) => viewFromFixture(s, owner).development!;
export const exploreStep = (view: PlayerView, unit: number): Order | null => JSON.parse(explore_step(JSON.stringify(view), unit));

/** Let the core lay Station and Roadworks links, preserving the arranged scene's other fields. */
export function refreshRoads(s: MState): void {
  const after = resolveFixture(s);
  s.road = after.road;
  s.roadHub = after.roadHub;
  s.roaded = after.roaded;
}

// Use real Station roads, leaving the city's buildings and wonder ownership unchanged.
export function connectForTrade(s: MState): void {
  const hub = s.cities.find((city) => city.owner === 0)!;
  const original = s.players[0].hallCity;
  hub.buildings.push('YamRelayStation');
  s.players[0].hallCity = hub.id;
  for (const p of s.players) p.explored.fill(1);
  refreshRoads(s);
  hub.buildings.pop();
  s.players[0].hallCity = original;
}

/** Ask core to derive visibility from the edited fixture, then remember only what it reveals. */
export function refreshVision(s: MState): void {
  const game = engine().load(coreFixture(s));
  try {
    for (const p of s.players) {
      const view = JSON.parse(game.view(p.id)) as PlayerView;
      const owner = s.knownOwner[p.team] ??= Array(s.terrain.length).fill(-1);
      const terrain = s.knownTerrain ??= {};
      const known = terrain[p.team] ??= Array(s.terrain.length).fill(0);
      const ruins = s.knownRuins ??= {};
      const knownRuin = ruins[p.team] ??= Array(s.terrain.length).fill(0);
      for (let i = 0; i < view.tiles.length; i++) if (view.tiles[i].visible) {
        p.explored[i] = 1;
        known[i] = 1;
        owner[i] = view.tiles[i].owner ?? -1;
        knownRuin[i] = view.tiles[i].ruin ? 1 : 0;
      }
    }
  } finally { game.free(); }
}

/** Native core client with a mutable fixture projection for tests that arrange a mid-game scene. */
export class FixtureClient extends WasmClient {
  private fixture: MState | null = null;
  private fixtureSnapshot: string | null = null;
  constructor() { super(engine() as ConstructorParameters<typeof WasmClient>[0]); }
  override async newGame(setup: GameSetup): Promise<void> { this.fixture = null; this.fixtureSnapshot = null; await super.newGame(setup); }
  override load(json: string): void {
    const raw = JSON.parse(json);
    this.fixture = Array.isArray(raw.terrain) ? raw as MState : null;
    super.load(this.fixture ? coreFixture(this.fixture) : json);
    this.fixtureSnapshot = this.fixture ? JSON.stringify(this.fixture) : null;
  }
  debugState(): MState {
    if (!this.fixture) {
      this.fixture = stateFromCore(super.save());
      this.fixtureSnapshot = JSON.stringify(this.fixture);
    }
    return this.fixture;
  }
  private sync() {
    if (!this.fixture) return;
    const current = JSON.stringify(this.fixture);
    if (current !== this.fixtureSnapshot) {
      super.load(coreFixture(this.fixture));
      this.fixtureSnapshot = current;
    }
  }
  override view(player: number): PlayerView { this.sync(); return { ...super.view(player) }; }
  override validate(player: number, orders: Order[]): OrderError[] { this.sync(); return super.validate(player, orders); }
  override forecast(player: number, unit: number, target: Hex, mode: AttackMode, pendingPromotions?: import('../types').PendingPromotion[], pendingWars?: number[]): BattleForecast | null { this.sync(); return super.forecast(player, unit, target, mode, pendingPromotions, pendingWars); }
  override assault(player: number, unit: number, target: Hex, mode: AttackMode, alongside: AlongsideAttack[], pendingPromotions?: import('../types').PendingPromotion[], pendingWars?: number[], movement?: AssaultMovement): CityAssaultForecast | null { this.sync(); return super.assault(player, unit, target, mode, alongside, pendingPromotions, pendingWars, movement); }
  override combinedForecast(player: number, target: Hex, attacks: import('../types').CombinedAttackInput[], queueRevision?: number, departing?: number[], pendingPromotions?: import('../types').PendingPromotion[], pendingWars?: number[], staying?: number[]): import('../types').CombinedUnitForecast | null { this.sync(); return super.combinedForecast(player, target, attacks, queueRevision, departing, pendingPromotions, pendingWars, staying); }
  /** An AI seat given orders plays them this turn, as a human seat would, then is an AI again: its own plan would move a Settler to a better site. */
  override endTurn(orders: Record<number, Order[]>): TurnResult {
    const staged = this.debugState().players.filter((p) => !p.isHuman && orders[p.id]?.length).map((p) => p.id);
    const seat = (human: boolean) => {
      const f = this.debugState();
      for (const id of staged) { f.players[id].isHuman = human; f.setup.players[id].is_human = human; }
    };
    if (staged.length) seat(true);
    this.sync();
    const human = this.debugState().players;
    const result = super.endTurn(Object.fromEntries(Object.entries(orders).filter(([id]) => human[Number(id)]?.isHuman)));
    this.fixture = null;
    this.fixtureSnapshot = null;
    if (staged.length) seat(false);
    return result;
  }
  override save(): string { this.sync(); return super.save(); }
}
