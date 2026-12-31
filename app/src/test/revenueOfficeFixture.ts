// Eight Indian cities, for the Revenue Office's screen tour and the Food advice of a city far from the capital (#4755).
import { fromOffset } from '../hex';
import { FixtureClient, createState, makeStandardSetup, refreshVision, spawnUnit, blankMap } from './fixtureEngine';

/** Eight Indian cities, three of them with a Revenue Office, and one Byzantine rival far away. */
export function eightCities() {
  const setup = makeStandardSetup('99327', 'India', 'Byzantium', 'Explorer', 'Rival');
  setup.width = 30; setup.height = 14;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: (['India', 'Byzantium'] as const)[i] }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 12; row++) for (let col = 1; col <= 28; col++) s.terrain[row * s.width + col] = 'Plains';
  for (const p of s.players) { p.explored.fill(1); p.gold = 300; }
  const sites: [number, number, number][] = [[0, 3, 3], [0, 7, 3], [0, 11, 3], [0, 15, 3], [0, 3, 8], [0, 7, 8], [0, 11, 8], [0, 15, 8], [1, 25, 5]];
  for (const [owner, col, row] of sites) spawnUnit(s, owner, 'Settler', fromOffset(col, row), false);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  client.endTurn(Object.fromEntries([0, 1].map((p) => [p, s.units.filter((u) => u.owner === p).map((u) => ({ type: 'FoundCity' as const, unit: u.id }))])));
  const f = client.debugState();
  for (const c of f.cities) c.population = 4;
  f.players[0].techs = [...new Set([...(f.players[0].techs ?? []), 'BronzeWorking', 'Currency'])] as typeof f.players[0]['techs'];
  const mine = f.cities.filter((c) => c.owner === 0);
  const capital = mine.find((c) => c.isCapital) ?? mine[0];
  const others = mine.filter((c) => c !== capital);
  for (const c of [capital, others[0], others[1]]) c.buildings = [...(c.buildings ?? []), 'Market'];
  const noOffice = others[2];
  noOffice.producing = null; noOffice.productionQueue = [];
  refreshVision(f);
  return { fixture: f, noOffice: noOffice.id };
}
