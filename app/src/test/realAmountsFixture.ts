// One Indian empire for the amounts shown before a choice (#4879): a Settler beside a far site with a natural wonder on
// it, a site inside the network, a wonder a city can buy, and technologies that add a percentage.
import { fromOffset, tileIndex } from '../hex';
import type { TechId, Wonder } from '../types';
import { refreshVision, spawnUnit } from './fixtureEngine';
import { eightCities } from './revenueOfficeFixture';

export function realAmounts() {
  const { fixture: f } = eightCities();
  // Room to settle: the four eastern cities are gone, and so is their land.
  const mine = f.cities.filter((c) => c.owner === 0), gone = new Set(mine.filter((c) => c.pos.q + Math.floor(c.pos.r / 2) >= 11).map((c) => c.id));
  f.cities = f.cities.filter((c) => !gone.has(c.id));
  f.tileCity.forEach((id, i) => { if (gone.has(id)) { f.tileCity[i] = -1; f.owner[i] = -1; } });
  const near = fromOffset(10, 6), far = fromOffset(15, 6);
  const settler = spawnUnit(f, 0, 'Settler', fromOffset(12, 6), false);
  const city = f.cities.find((c) => c.owner === 0 && !c.isCapital)!;
  const put = (at: { q: number; r: number }, wonder: Wonder, terrain: 'Hills' | 'Forest' | 'Desert') => {
    f.wonder ??= f.terrain.map(() => null);
    const i = tileIndex(at, f.width, f.height);
    f.wonder[i] = wonder; f.terrain[i] = terrain;
  };
  put(fromOffset(16, 6), 'VictoriaFalls', 'Hills');
  // Two tiles from the capital's centre: its borders touch it, and nobody owns it.
  const wonder = fromOffset(5, 3);
  put(wonder, 'IguazuFalls', 'Forest');
  for (const c of f.cities.filter((c) => c.owner === 0)) c.buildings = [...new Set([...(c.buildings ?? []), 'University'])] as typeof c.buildings;
  // Scientific Method belongs to the standard game's technologies.
  Object.assign(f.setup, { industry: true, rule_experiments: { ...f.setup.rule_experiments, industry: true } });
  const known: TechId[] = ['Irrigation', 'Currency', 'BronzeWorking', 'Writing'];
  f.players[0].techs = known;
  refreshVision(f);
  for (const p of f.players) p.explored.fill(1);
  return { fixture: f, settler: settler.id, near, far, wonder, city: city.id };
}

/** A site whose card has every line at once: resources, network, corruption, two wonders, a province, foreign land, unexplored land and an unseen city's risk. */
export function crowdedSite() {
  const { fixture: f, settler } = realAmounts();
  const site = fromOffset(11, 5), at = (col: number, row: number) => tileIndex(fromOffset(col, row), f.width, f.height);
  f.units = f.units.map((u) => (u.id === settler ? { ...u, pos: fromOffset(8, 6) } : u));
  f.wonder!.fill(null);
  for (const [col, row, wonder] of [[12, 5, 'GiantsCauseway'], [12, 4, 'VictoriaFalls']] as const) { f.wonder![at(col, row)] = wonder; f.terrain[at(col, row)] = 'Hills'; }
  f.resource ??= f.terrain.map(() => null);
  for (const [col, row, resource] of [[10, 5, 'Wheat'], [12, 6, 'Cattle'], [11, 7, 'Copper'], [10, 7, 'Iron']] as const) f.resource[at(col, row)] = resource;
  // Allahabad stands one tile farther west, so the Settler may found where it stands and its Found City button is live.
  const near = f.cities.find((c) => c.name === 'Allahabad')!;
  f.tileCity[tileIndex(near.pos, f.width, f.height)] = near.id;
  near.pos = { q: near.pos.q - 1, r: near.pos.r };
  // The Settler sees a rival's border, and its city could stand in the land nobody sees now.
  const rival = f.cities.find((c) => c.owner === 1)!;
  f.owner[at(9, 6)] = 1; f.tileCity[at(9, 6)] = rival.id;
  refreshVision(f);
  for (const p of f.players) { p.explored.fill(1); p.explored[at(14, 5)] = 0; f.knownTerrain![p.team]![at(14, 5)] = 0; }
  return { fixture: f, settler, site };
}

/** A natural wonder's card in every kind, with long names, while a Settler waits for orders. `says`: the line that makes the kind. */
export const WONDER_CARDS = [
  { kind: 'takeable, Egypt', faction: 'Egypt', wonder: 'IguazuFalls', says: / would get \+\d+ Food from it each turn\. Surplus Food builds\.$/ },
  { kind: 'takeable with no gain', faction: 'India', wonder: 'GreatBarrierReef', poor: true, at: [9, 3], says: / would get no extra Science from it each turn\.$/ },
  { kind: 'owned', faction: 'India', wonder: 'GreatBarrierReef', owner: 0, says: /^Held by your city .+, where that bonus is \d+ Science a turn\.$/ },
  { kind: 'owned and useless', faction: 'Egypt', wonder: 'GiantsCauseway', owner: 0, says: /^Held by your city .+\. Your cities make no Production, so it adds nothing\.$/ },
  { kind: 'useless', faction: 'Egypt', wonder: 'GiantsCauseway', says: /own it\. Your cities make no Production, so it adds nothing\.$/ },
  { kind: 'amount not known', faction: 'Egypt', wonder: 'IguazuFalls', tomb: true, says: /^Unclaimed: grow a city's borders over it to own it\.$/ },
  { kind: 'out of reach', faction: 'India', wonder: 'GiantsCauseway', at: [10, 4], says: /^Unclaimed: grow a city's borders over it to own it\.$/ },
  { kind: 'held by a rival', faction: 'India', wonder: 'GiantsCauseway', owner: 1, says: /^Held by / },
] as const satisfies readonly { kind: string; faction: 'Egypt' | 'India'; wonder: Wonder; owner?: 0 | 1; at?: readonly [number, number]; poor?: boolean; tomb?: boolean; says: RegExp }[];

export function wonderCard(card: { faction: 'Egypt' | 'India'; wonder: Wonder; owner?: 0 | 1; at?: readonly [number, number]; poor?: boolean; tomb?: boolean }) {
  const { fixture: f, settler, wonder } = realAmounts();
  const tile = card.at ? fromOffset(...card.at) : wonder, i = tileIndex(tile, f.width, f.height);
  f.players[0].faction = card.faction; f.setup.players[0]!.faction = card.faction;
  const mine = f.cities.filter((c) => c.owner === 0), names = card.faction === 'Egypt' ? ['Hierakonpolis', 'Deir el-Medina', 'Herakleopolis', 'Antinoopolis'] : ['Fatehpur Sikri', 'Murshidabad', 'Ranthambore', 'Daulatabad'];
  mine.forEach((c, n) => { c.name = names[n]!; if (card.poor) { c.population = 1; c.buildings = []; } });
  f.wonder!.fill(null); f.wonder![i] = card.wonder; f.terrain[i] = card.wonder === 'GreatBarrierReef' ? 'Coast' : card.wonder === 'IguazuFalls' ? 'Forest' : 'Hills';
  if (card.owner !== undefined) { f.owner[i] = card.owner; f.tileCity[i] = (card.owner === 0 ? mine[0]! : f.cities.find((c) => c.owner === 1)!).id; }
  f.players[0].tombWork = card.tomb;
  refreshVision(f);
  for (const p of f.players) p.explored.fill(1);
  return { fixture: f, settler, tile };
}
