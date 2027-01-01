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
