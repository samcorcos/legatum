import { fromOffset } from '../hex';
import { createState, keepAliveCity, makeStandardSetup, blankMap } from './fixtureEngine';

/** A clear grassland map for tests that place their own cities and combatants; each empire keeps a
 *  small city on the bottom row so it survives turn end. */
export function swissWarFixture({ teams = [0, 1], gold }: { teams?: readonly number[]; gold?: number } = {}) {
  const setup = makeStandardSetup('7', 'Switzerland', 'Switzerland', 'A', 'B');
  setup.width = 20;
  setup.height = 12;
  setup.players = setup.players.slice(0, teams.length).map((p, i) => ({
    ...p, faction: 'Switzerland', team: teams[i], is_human: true,
  }));
  const s = createState(setup);
  for (const relation of s.diplomacy!.relations) relation.state = 'War';
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  s.knownOwner = {}; s.knownCities = {}; s.knownRuins = {};
  for (const p of s.players) {
    if (gold !== undefined) p.gold = gold;
    p.explored.fill(0);
    keepAliveCity(s, p.id, fromOffset(1 + 6 * p.id, 11));
  }
  return s;
}
