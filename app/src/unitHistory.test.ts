import { expect, it } from 'vitest';
import { FACTIONS, UNIT_KINDS, itemName } from './data';
import type { UnitKind } from './types';
import { UNIT_HISTORY, unitInGame } from './unitHistory';

const words = (text: string) => text.split(/\s+/).filter(Boolean).length;

it('has an article for every unit', () => {
  expect(Object.keys(UNIT_HISTORY).sort()).toEqual([...UNIT_KINDS].sort());
});

it.each(Object.keys(UNIT_HISTORY) as UnitKind[])('has a sourced %s article of 80 to 150 words, with its game line, for every people', (unit) => {
  const article = UNIT_HISTORY[unit]!;
  expect(article.title.replace('History of the ', 'History of ')).toBe(`History of ${itemName({ kind: 'Unit', unit })}`);
  expect(article.more?.length).toBeGreaterThanOrEqual(2);
  expect(new Set(article.sources.map(s => s.url)).size).toBe(article.sources.length);
  expect(article.sources.length).toBeGreaterThanOrEqual(2);
  for (const source of article.sources) expect(source.url).toMatch(/^https:\/\//);
  for (const faction of [undefined, ...FACTIONS]) for (const industry of [true, false]) {
    const line = unitInGame(unit, faction, industry);
    const n = words(`${article.summary} ${line}`);
    expect(n, faction).toBeGreaterThanOrEqual(80);
    expect(n, faction).toBeLessThanOrEqual(150);
    expect(line, faction).not.toContain('..');
  }
});

it('takes what each one does from the live rules, in the viewer’s own names', () => {
  expect(unitInGame('Knight', undefined, true)).toMatch(/^Needs Chivalry\. 38 strength, 4 moves\. Riders of the Medieval era/);
  expect(unitInGame('Settler', 'Athens', true)).toMatch(/^2 moves\. Founds a new city\./);
  for (const [unit, faction] of [['Settler', 'Rome'], ['Knight', 'Aztecs']] as const) expect(unitInGame(unit, faction, true)).toBe('Your people can’t train it.');
  const elephant = unitInGame('Knight', 'India', true);
  expect(elephant).toMatch(/no penalty charging a city\. Needs Chivalry\. 45 strength, 3 moves/);
  expect(elephant).not.toMatch(/−\d+% charging a city/);
  // A people's own unit is named, with what sets it apart, and the technology is said once.
  expect(unitInGame('Phalangite', 'Rome', true)).toMatch(/^Your people train the Legionary instead\. A city it founds starts at population 2\. Needs Mathematics\. 24 strength/);
  expect(unitInGame('Spearman', 'Sparta', true)).toMatch(/^Your people train the Spartan Hoplite instead\. \+\d+ strength beside another Hoplite\. 80 Production, 20 strength/);
  expect(unitInGame('Pikeman', 'Byzantium', true).match(/Needs Feudalism/g)).toHaveLength(1);
});
