import { expect, it } from 'vitest';
import { cityHistory, historyOf, namedPieces } from './historyLookup';
import { KESHIG_KIND, RULES } from './data';
import { karakorum, keshig } from './pilotHistory';

it('selects the history of the named piece and preserves the ordinary unit', () => {
  const item = { kind: 'Unit', unit: KESHIG_KIND } as const;
  expect(historyOf(item, 'Mongols')).toBe(keshig);
  expect(historyOf(item, 'Germany')?.title).toBe('History of the Cataphract');
  expect(historyOf({ kind: 'Building', building: 'BletchleyPark' })?.title).toBe('Bletchley Park');
});

it('matches only the actual city name, regardless of current owner', () => {
  expect(cityHistory.get('Karakorum')).toBe(karakorum);
  expect(cityHistory.has('New Karakorum')).toBe(false);
  expect(cityHistory.has('Karakorum Colony 1')).toBe(false);
});

it('covers every faction replacement by the name the engine shows', () => {
  const names = Object.values(RULES.factionNames).flatMap(group => Object.values(group));
  expect(namedPieces.map(p => p.name).sort()).toEqual(names.sort());
  for (const { name, item, people, article } of namedPieces) {
    expect(article.title, name).toContain(name);
    expect(historyOf(item, people)).toBe(article);
    expect(article.sources.length).toBeGreaterThanOrEqual(2);
    expect(article.more?.length).toBeGreaterThanOrEqual(2);
  }
});
