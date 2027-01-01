import { expect, it } from 'vitest';
import { BUILDING_HISTORY, buildingInGame, buildingsWithHistory } from './buildingHistory';
import { FACTIONS, itemName } from './data';
import type { BuildingKind } from './types';

const words = (text: string) => text.split(/\s+/).filter(Boolean).length;
const WRITTEN = Object.keys(BUILDING_HISTORY) as BuildingKind[];

it.each(WRITTEN)('has a sourced %s article of 80 to 150 words, with its game line, for every people', (building) => {
  const article = BUILDING_HISTORY[building]!;
  expect(buildingsWithHistory(true)).toContain(building);
  expect(article.title.replace('History of the ', 'History of ')).toBe(`History of ${itemName({ kind: 'Building', building })}`);
  expect(article.sources.length).toBeGreaterThanOrEqual(2);
  for (const source of article.sources) expect(source.url).toMatch(/^https:\/\//);
  for (const faction of [undefined, ...FACTIONS]) {
    const line = buildingInGame(building, faction, true);
    const n = words(`${article.summary} ${line}`);
    expect(n, faction).toBeGreaterThanOrEqual(80);
    expect(n, faction).toBeLessThanOrEqual(150);
    expect(line, faction).not.toContain('..');
  }
});

it('takes what each one does from the live rules, in the viewer’s own names', () => {
  expect(buildingInGame('Granary', undefined, true)).toBe('+2 Food. Upgrades to the Mill with Feudalism.');
  expect(buildingInGame('Forge', undefined, true)).toMatch(/^Needs Iron Working\. Makes 1 Steel each turn\..*Upgrades your Workshop\./);
  expect(buildingInGame('Forge', undefined, false)).not.toContain('Steel');
  // A people's own building is named, and nothing else of theirs comes with it.
  expect(buildingInGame('Walls', 'Rome', true)).toMatch(/^Castrum replaces Walls/);
  for (const industry of [true, false]) expect(buildingInGame('Roadworks', 'Inca', industry)).toMatch(/^Your people build the Tambos instead\. \+1 Food; links cities within 10 tiles.*heal 10 more health\.$/);
  expect(buildingInGame('Agoge', 'Athens', true)).toBe('Only Sparta can build an Agoge.');
  expect(buildingInGame('Market', 'Inca', true)).toBe('Your empire has no use for it, so you never build it.');
});

it('gives the Forge the population it needs in this game, Germany’s included', () => {
  expect(buildingInGame('Forge', 'Rome', true)).toContain('Needs 3 population.');
  expect(buildingInGame('Forge', 'Rome', false)).toContain('Needs 4 population.');
  expect(buildingInGame('Forge', 'Germany', true)).toContain('Ruhr Foundry replaces Forge: +6 Production. Needs Iron Working. Upgrades a Workshop in a city of 3 or more.');
  expect(buildingInGame('Forge', 'Germany', true)).not.toContain('320');
  expect(buildingInGame('Forge', 'Germany', false)).toContain('a city of 4 or more');
});

it('lists a building only in a game where somebody can build it', () => {
  expect(buildingsWithHistory(true)).toContain('MunitionsWorks');
  expect(buildingsWithHistory(false)).not.toContain('MunitionsWorks');
});
