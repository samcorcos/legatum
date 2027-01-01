// A narrow island: several turns of safe exploration, one ruin, then a finite frontier.
import { RULES } from '../data';
import { fromOffset } from '../hex';
import { makeStandardSetup, createState, keepAliveCity, spawnUnit, blankMap } from './fixtureEngine';
import { refreshVision } from './fixtureEngine';
import type { MState } from './fixtureState';

/** `keepAlive`: each empire holds a city (the rival's at 0,0, ours beside the Scout's start), since an
 *  empire without one is eliminated at turn end. Off for fixtures whose Settlers found on the first turn. */
export function explorationFixture({ keepAlive = true }: { keepAlive?: boolean } = {}): MState {
  const setup = makeStandardSetup('99123', 'India', 'Byzantium', 'Explorer', 'Rival');
  setup.width = 20; setup.height = 10;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0 }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let col = 2; col <= 15; col++) s.terrain[4 * s.width + col] = 'Plains';
  s.terrain[0] = 'Plains';
  s.ruin[4 * s.width + 8] = 1;
  for (const p of s.players) { p.explored.fill(0); p.gold = 10000; }
  spawnUnit(s, 0, 'Scout', fromOffset(3, 4), false).id = 0;
  if (keepAlive) { keepAliveCity(s, 0, fromOffset(2, 4)); keepAliveCity(s, 1, fromOffset(0, 0)); }
  else {
    spawnUnit(s, 0, 'Settler', fromOffset(2, 4), false).id = 1;
    spawnUnit(s, 1, 'Settler', fromOffset(0, 0), false).id = 2;
  }
  refreshVision(s);
  return s;
}

/** For scenes that open up the whole map: move the keep-alive cities to opposite corners. */
export function keepAliveInCorners(s: MState): void {
  s.cities = []; s.owner.fill(-1); s.tileCity.fill(-1); s.nextCityId = 0;
  keepAliveCity(s, 0, fromOffset(0, 0)); keepAliveCity(s, 1, fromOffset(s.width - 1, s.height - 1));
}

/** Translate fixture data only; zero bitsets avoid JSON's u64 precision limit. */
export function explorationCoreSave(s = explorationFixture()): string {
  return JSON.stringify({
    save_version: RULES.saveVersion, mission_edition: 5,
    setup: s.setup, turn: s.turn, winner: null, finished: false,
    map: { width: s.width, height: s.height, tiles: s.terrain.map((terrain, i) => ({ terrain, ruin: !!s.ruin[i],
      owner: s.owner[i] < 0 ? null : s.owner[i], city: s.tileCity[i] < 0 ? null : s.tileCity[i] })) },
    players: s.players.map((p) => ({
      id: p.id, name: p.name, faction: p.faction, team: p.team, is_human: p.isHuman, alive: true,
      gold: p.gold, science_stored: 0, researching: null, techs: [],
      explored: { len: s.terrain.length, words: Array(Math.ceil(s.terrain.length / 64)).fill(0) },
      tile_memory: Array(s.terrain.length).fill(null), ruins_explored: 0, settlers_trained: 0,
      science_history: [], faction_goal_done: false,
    })),
    cities: Object.fromEntries(s.cities.map((c) => [c.id, { id: c.id, owner: c.owner, founder: c.founder, name: c.name, pos: c.pos,
      population: c.population, food_stored: c.food, production_stored: c.prod, producing: c.producing, bought: c.bought,
      buildings: c.buildings, hp: c.hp, grown_tiles: c.grownTiles, tiles_claimed: c.tilesClaimed,
      is_capital: c.isCapital, ...(c.originalCapital ? { original_capital: true } : {}), founded_turn: c.foundedTurn, resistance: c.resistance }])),
    units: Object.fromEntries(s.units.map((u) => [u.id, {
      id: u.id, owner: u.owner, kind: u.kind, pos: u.pos, hp: u.hp, moves_left: u.moves,
      goto: u.goto, fortify: u.fortify, acted: u.acted,
      ...(u.standing_order ? { standing_order: u.standing_order } : {}),
      ...(u.automation ? { automation: u.automation } : {}),
      ...(u.needs_orders ? { needs_orders: true } : {}),
    }])),
    next_unit_id: s.nextUnitId, next_city_id: s.nextCityId,
  });
}
