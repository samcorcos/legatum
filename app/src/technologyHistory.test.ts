import { expect, it } from 'vitest';
import { FACTIONS, techName, treeTechs } from './data';
import { TECHNOLOGY_HISTORY, techInGame } from './technologyHistory';
import { citiesFixture } from './test/citiesFixture';
import { viewFromFixture } from './test/fixtureEngine';
import type { Faction, TechId } from './types';

const words = (text: string) => text.split(/\s+/).filter(Boolean).length;
const WRITTEN = Object.keys(TECHNOLOGY_HISTORY) as TechId[];

it.each(WRITTEN)('has a sourced %s article of 80 to 150 words, with its game line, for every people', (tech) => {
  const article = TECHNOLOGY_HISTORY[tech]!;
  expect(treeTechs(true)).toContain(tech);
  expect(article.title.replace('History of the ', 'History of ')).toBe(`History of ${techName(tech, true)}`);
  expect(article.sources.length).toBeGreaterThanOrEqual(2);
  for (const source of article.sources) expect(source.url).toMatch(/^https:\/\//);
  for (const faction of [undefined, ...FACTIONS]) {
    const n = words(`${article.summary} ${techInGame(tech, faction, true)}`);
    expect(n, faction).toBeGreaterThanOrEqual(80);
    expect(n, faction).toBeLessThanOrEqual(150);
    expect(techInGame(tech, faction, true), faction).not.toContain('..');
  }
});

it('takes what each one does from the live rules, in the viewer’s own names', () => {
  expect(techInGame('Mining', undefined, true)).toContain('Reveals Iron on the map.');
  expect(techInGame('IronWorking', undefined, true)).toMatch(/^Unlocks Forge\..*Reveals Coal on the map\.$/);
  expect(techInGame('IronWorking', 'Germany', true)).toMatch(/^Unlocks Ruhr Foundry\./);
  expect(techInGame('Currency', undefined, true)).toBe('Unlocks Market.');
  // Iron Working shows Coal only in an Industry game.
  expect(techInGame('IronWorking', undefined, false)).not.toContain('Reveals Coal');
});

it('names only the wonders a people’s missions can ask for', () => {
  const inGame = (faction: Faction, tech: TechId) => {
    const state = citiesFixture();
    state.players[0]!.faction = faction;
    return techInGame(tech, faction, true, viewFromFixture(state, 0).research.unlocks);
  };
  for (const faction of ['Egypt', 'Mongols'] as const) {
    expect(inGame(faction, 'Philosophy')).toBe('+1 Science in every city.');
    expect(inGame(faction, 'Masonry')).not.toContain('Marib Dam');
  }
  expect(inGame('Mongols', 'Guilds')).toContain('Unlocks Grand Canal.');
  expect(inGame('Egypt', 'Guilds')).not.toContain('Grand Canal');
  expect(inGame('Athens', 'Philosophy')).toContain('Unlocks Library of Alexandria.');
});
