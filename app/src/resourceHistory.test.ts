import { expect, it } from 'vitest';
import { RESOURCE_HISTORY, resourceInGame } from './resourceHistory';
import { buildingIndustryCosts, recipeMakes, recipeUses } from './industry';
import { MATERIALS } from './resources';

const words = (text: string) => text.split(/\s+/).filter(Boolean).length;

it('has one sourced article for every strategic resource and good', () => {
  expect(Object.keys(RESOURCE_HISTORY).sort()).toEqual([...MATERIALS].sort());
  for (const kind of MATERIALS) {
    const article = RESOURCE_HISTORY[kind]!;
    expect(article.title).toBe(`History of ${kind}`);
    expect(article.sources.length, kind).toBeGreaterThanOrEqual(2);
    for (const source of article.sources) expect(source.url).toMatch(/^https:\/\//);
  }
});

it.each(MATERIALS)('keeps the %s article between 80 and 150 words, with its game line', (kind) => {
  const n = words(`${RESOURCE_HISTORY[kind]!.summary} ${resourceInGame(kind, undefined, true)}`);
  expect(n).toBeGreaterThanOrEqual(80);
  expect(n).toBeLessThanOrEqual(150);
});

it('takes what each one does from the live rules', () => {
  expect(resourceInGame('Iron', undefined, true)).toContain('reveals Iron on the map.');
  expect(resourceInGame('Iron', 'Germany', true)).toContain('Ruhr Foundr');
  // The card's own figure: Germany doubles a deposit, and Steam Power doubles Iron again.
  expect(resourceInGame('Iron', 'Germany', true, ['SteamPower'])).toContain('gives 4 Iron a turn');
  const [iron] = buildingIndustryCosts('Forge');
  expect(resourceInGame('Steel', undefined, true)).toContain(`${iron!.amount} ${iron!.kind}`);
  expect(resourceInGame('Steel', undefined, true)).toContain(`Each turn it turns ${recipeUses('Steel')} into ${recipeMakes('Steel')}.`);
});
