// Costs in materials, and the words for having too little (#4200).
import { expect, it } from 'vitest';
import { costText, freeStock, materialShortage, needAmount, shortAmount, shortKind, shortageText, turnsUntil } from './stockpile';
import { stockRow } from './test/stockFixture';
import type { Cost, SupplyKind } from './types';

const cost = (amount: number, kind: SupplyKind): Cost => ({ kind, amount });

it('writes a cost as an amount of each material', () => {
  expect(costText([])).toBeNull();
  expect(costText([cost(50, 'Iron')])).toBe('50 Iron');
  expect(costText([cost(30, 'Microchips'), cost(30, 'Munitions')])).toBe('30 Microchips · 30 Munitions');
});

it('says what you have, what is set aside, and when there will be enough', () => {
  const steel = stockRow('Steel', 14, { aside: 10, income: 2 });
  expect(freeStock(steel)).toBe(4);
  expect(shortageText(steel, 50)).toBe('Needs 50 Steel: you have 4 free. +2\u00a0a\u00a0turn, ready in 23 turns.');
  expect(shortageText(stockRow('Iron', 9, { income: 3 }), 10)).toBe('Needs 10 Iron: you have 9. +3\u00a0a\u00a0turn, ready in 1 turn.');
  // Nothing comes in: the core's hint says how to earn it.
  expect(shortageText(stockRow('Coal', 0, { hint: 'Bring a Coal deposit inside your borders.' }), 10)).toBe('Needs 10 Coal: you have 0. Bring a Coal deposit inside your borders.');
});

it('keeps what a Peace takes this turn from new spending', () => {
  const owing = (held: number, reserve: number, aside = 0) => ({ ...stockRow('Iron', held, { aside }), peace_reserve: reserve });
  expect(freeStock(owing(10, 4))).toBe(6);
  expect(freeStock(owing(24, 4, 10))).toBe(10);
  expect(freeStock(owing(12, 4, 10))).toBe(0);
  expect(materialShortage([owing(10, 4)], [cost(10, 'Iron')])).toMatch(/^Needs 10 Iron: you have 6 free\./);
  expect(materialShortage([owing(14, 4)], [cost(10, 'Iron')])).toBeNull();
});

it('names the first material that is short', () => {
  const stock = [stockRow('Machines', 12), stockRow('Munitions', 3, { income: 1 })];
  expect(materialShortage(stock, [cost(12, 'Machines')])).toBeNull();
  expect(materialShortage(stock, [cost(12, 'Machines'), cost(20, 'Munitions')])).toMatch(/^Needs 20 Munitions: you have 3\./);
});

it('reads the material out of a refusal', () => {
  expect(shortKind('Siege: needs 10 Iron: you have 4.')).toBe('Iron');
  expect(shortKind('Hamburg cannot start Musketman: Needs 10 Niter: you have 0.')).toBe('Niter');
  expect(shortKind('Needs a working Factory')).toBeNull();
});

it('counts the turns from what each coming turn brings, not from today’s rate', () => {
  const iron = (...coming: number[]) => stockRow('Iron', 4, { income: 1, hint: 'Find more.', coming });
  expect(shortageText(iron(1, 2, 3, 4, 5, 6), 10)).toBe('Needs 10 Iron: you have 4. +1\u00a0a\u00a0turn, ready in 6 turns.');
  expect(shortageText(iron(1, 2, 3, 3, 3, 3), 10)).toBe('Needs 10 Iron: you have 4. You won\'t have enough within 6 turns.');
  expect(shortageText(iron(0, 0, 6), 10)).toBe('Needs 10 Iron: you have 4. Ready in 3 turns.');
  expect(shortageText(iron(0, 0), 10)).toBe('Needs 10 Iron: you have 4. Find more.');
  expect([1, 3, 6, 8, 9].map((n) => turnsUntil(iron(3, 6, 8, 8), n))).toEqual([1, 1, 2, 3, null]);
});

it('says what is left when this turn’s other orders keep the rest, and the amounts still read (#4798)', () => {
  const why = shortageText({ ...stockRow('Munitions', 20), promised: 20 }, 30);
  expect(why).toMatch(/^Needs 30 Munitions: you have 20 left after your queued orders\. /);
  expect(why.split('. ')[0]!.split(' ').length).toBeLessThanOrEqual(12);
  expect([shortKind(why), needAmount(why), shortAmount(why)]).toEqual(['Munitions', 30, 10]);
});
