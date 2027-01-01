import { expect, it } from 'vitest';
import { FACTIONS, FACTION_INFO } from './data';
import { PEOPLE_HISTORY, peopleInGame } from './peopleHistory';

const words = (text: string) => text.split(/\s+/).filter(Boolean).length;

it.each(FACTIONS)('has a sourced %s article of 80 to 150 words, with its game line', (faction) => {
  const article = PEOPLE_HISTORY[faction];
  expect(article.title.replace('History of the ', 'History of ')).toBe(`History of ${FACTION_INFO[faction].name}`);
  expect(article.sources.length).toBeGreaterThanOrEqual(2);
  for (const source of article.sources) expect(source.url).toMatch(/^https:\/\//);
  const line = peopleInGame(faction);
  const n = words(`${article.summary} ${line}`);
  expect(n).toBeGreaterThanOrEqual(80);
  expect(n).toBeLessThanOrEqual(150);
  expect(line).not.toMatch(/undefined|\.\./);
});

it('takes how each one plays from its faction sheet', () => {
  expect(peopleInGame('Rome')).toMatch(/^Strength: A melee veteran at full health can become a city\. Price: Rome cannot train or buy Settlers\./);
  // What a faction's own unit costs is on that unit's card.
  expect(peopleInGame('Mongols')).not.toContain('Keshig');
});
