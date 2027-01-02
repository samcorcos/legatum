import { fromOffset, within } from '../hex';
import { coreFixture } from './coreFixture';
import { createState, makeStandardSetup, spawnUnit, blankMap } from './fixtureEngine';
import { beginGreatDeed } from './fixtureEngine';
import { thresholdsFor } from '../promotion';
import { idxOf, refreshVision } from './fixtureEngine';
import type { Faction, TechId } from '../types';
import type { MCity, MState } from './fixtureState';

/** A city owning its ring and one grown tile per population above 1, like a real one (population is territory). */
function city(s: MState, owner: number, col: number, row: number, name: string, population: number, capital = false): MCity {
  const c: MCity = { id: s.nextCityId++, owner, founder: owner, name, pos: fromOffset(col, row), population,
    food: 4, prod: 0, producing: null, bought: null, buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0,
    isCapital: capital, foundedTurn: 1, resistance: 0 };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { const i = idxOf(s, h); s.owner[i] = owner; s.tileCity[i] = c.id; }
  for (const h of within(c.pos, 7)) {
    if (c.grownTiles.length >= population - 1) break;
    const i = idxOf(s, h);
    if (i < 0 || s.owner[i] >= 0) continue;
    s.owner[i] = owner; s.tileCity[i] = c.id; c.grownTiles.push(h); c.tilesClaimed++;
  }
  return c;
}

function base(seed: string, human: Faction, ai: { faction: Faction; name: string }[]) {
  const setup = makeStandardSetup(seed, human, ai[0].faction, 'Ada', 'Bo');
  setup.width = 30; setup.height = 22;
  setup.players = [
    { ...setup.players[0], team: 0, is_human: true },
    ...ai.map((a, i) => ({ name: a.name, faction: a.faction, team: i + 1, is_human: false })),
  ];
  setup.barbarians = false;
  const s = createState(setup);
  blankMap(s, 'Grassland'); s.owner.fill(-1); s.tileCity.fill(-1); s.ruin.fill(0); s.wonder = undefined;
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  for (const relation of s.diplomacy?.relations ?? []) relation.state = 'Peace';
  for (const p of s.players) p.gold = 300;
  return s;
}

/** Egypt with two cities and a rival: the Royal Tomb's work is `turns` along, on (`working`) or not. */
export function tombState(turns = 0, working = false): MState {
  const s = base('710108', 'Egypt', [{ faction: 'Celts', name: 'AI 2' }]);
  const capital = city(s, 0, 8, 7, 'Thebes', 6, true);
  city(s, 0, 14, 10, 'Memphis', 4);
  city(s, 1, 26, 4, 'Greenwatch', 4, true);
  spawnUnit(s, 0, 'Spearman', capital.pos, false);
  s.players[0].tombTurns = turns;
  s.players[0].tombWork = working;
  s.turn = 80;
  beginGreatDeed(s, 0);
  refreshVision(s);
  return s;
}

/** The Athens with two rivals: Share the Learning is available. */
export function broadcastState(): MState {
  const s = base('710102', 'Athens', [{ faction: 'Celts', name: 'AI 2' }, { faction: 'Mongols', name: 'AI 3' }]);
  city(s, 0, 8, 7, 'Listening Deep', 6, true);
  city(s, 0, 15, 12, 'Quiet Relay', 4);
  city(s, 1, 25, 5, 'Greenwatch', 4, true);
  city(s, 2, 24, 17, 'Waystation', 4, true);
  spawnUnit(s, 0, 'Scout', fromOffset(12, 9), false);
  s.turn = 90;
  beginGreatDeed(s, 0);
  // Athens has met the Celts and not the Mongols: the confirm names one receiver and hides the other.
  s.diplomacy!.contacts = [[0, 1]];
  refreshVision(s);
  return s;
}

const KNOWN: TechId[] = ['BronzeWorking', 'Irrigation', 'Currency'];

/** A Celts human who has just received the Athens' broadcast: three free technologies to choose. */
export function freeTechsState(): MState {
  const s = base('710103', 'Celts', [{ faction: 'Athens', name: 'AI 2' }, { faction: 'Mongols', name: 'AI 3' }]);
  city(s, 0, 8, 7, 'Greenhold', 5, true);
  city(s, 0, 15, 12, 'Thornwatch', 3);
  city(s, 1, 25, 5, 'Listening Deep', 6, true);
  city(s, 2, 24, 17, 'Waystation', 4, true);
  spawnUnit(s, 0, 'Scout', fromOffset(12, 9), false);
  s.players[0].techs = [...KNOWN];
  s.players[0].freeTechsPending = 3;
  s.players[0].freeTechsFrom = 1;
  s.turn = 91;
  refreshVision(s);
  return s;
}

/**
 * The Sparta with an Agoge in Ironhold, a plain Stonewatch, and veterans: two level-3 and a
 * level-6 in the shrine city, a level-5 waiting in Stonewatch, and a green soldier. Honour the Fallen
 * is 0 of 3 (`retired` sets how many are done already).
 */
export function retireState(retired = 0): MState {
  const s = base('710104', 'Sparta', [{ faction: 'Celts', name: 'AI 2' }]);
  const agoge = city(s, 0, 8, 7, 'Ironhold', 6, true);
  agoge.buildings = ['Agoge'];
  const plain = city(s, 0, 17, 11, 'Stonewatch', 4);
  city(s, 1, 25, 5, 'Greenwatch', 4, true);
  const xp = (level: number) => thresholdsFor('Sparta')[level - 1];
  const stand = (kind: 'Spearman' | 'Pikeman', at: MCity, level: number, hp = 100) => { const u = spawnUnit(s, 0, kind, at.pos, false); u.xp = level ? xp(level) : 0; u.hp = hp; return u; };
  stand('Spearman', agoge, 4); stand('Spearman', agoge, 6, 70); stand('Pikeman', agoge, 4, 85);
  stand('Spearman', plain, 5); stand('Spearman', plain, 1);
  s.players[0].veteransRetired = retired;
  if (retired >= 3) s.players[0].factionGoalDone = true;
  s.turn = 130;
  beginGreatDeed(s, 0);
  refreshVision(s);
  return s;
}

export const retireCoreSave = (retired = 0) => coreFixture(retireState(retired));
export const broadcastCoreSave = () => coreFixture(broadcastState());
export const freeTechsCoreSave = () => coreFixture(freeTechsState());
