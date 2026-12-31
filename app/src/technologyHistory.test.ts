import { expect, it } from 'vitest';
import { FACTIONS, TECH_NAME, treeTechs } from './data';
import { TECHNOLOGY_HISTORY, techInGame } from './technologyHistory';
import type { TechId } from './types';

const words = (text: string) => text.split(/\s+/).filter(Boolean).length;
const WRITTEN = Object.keys(TECHNOLOGY_HISTORY) as TechId[];

it.each(WRITTEN)('has a sourced %s article of 80 to 150 words, with its game line, for every people', (tech) => {
  const article = TECHNOLOGY_HISTORY[tech]!;
  expect(treeTechs(true)).toContain(tech);
  expect(article.title).toBe(`History of ${TECH_NAME[tech]}`);
  expect(article.sources.length).toBeGreaterThanOrEqual(2);
  for (const source of article.sources) expect(source.url).toMatch(/^https:\/\//);
  for (const faction of [undefined, ...FACTIONS]) {
    const n = words(`${article.summary} ${techInGame(tech, faction, true)}`);
    expect(n, faction).toBeGreaterThanOrEqual(80);
    expect(n, faction).toBeLessThanOrEqual(150);
  }
});

it('takes what each one does from the live rules, in the viewer’s own names', () => {
  expect(techInGame('IronWorking', undefined, true)).toMatch(/^Unlocks Forge\..*Reveals Iron on the map\.$/);
  expect(techInGame('IronWorking', 'Germany', true)).toMatch(/^Unlocks Ruhr Foundry\./);
  expect(techInGame('Currency', undefined, true)).toBe('Unlocks Market.');
  // Machinery shows Coal only in an Industry game.
  expect(techInGame('Machinery', undefined, true)).toContain('Reveals Coal');
  expect(techInGame('Machinery', undefined, false)).not.toContain('Reveals Coal');
});
