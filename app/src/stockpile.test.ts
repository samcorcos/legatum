// Costs in materials, and the words for having too little (#4200).
import { expect, it } from 'vitest';
import { COST, costText, freeStock, inputShortage, materialShortage, shortKind, shortageText } from './stockpile';
import { stockRow } from './test/stockFixture';

it('writes a cost as 10 of each material', () => {
  expect(costText([])).toBeNull();
  expect(costText(['Iron'])).toBe('10 Iron');
  expect(costText(['Microchips', 'Munitions'])).toBe('10 Microchips · 10 Munitions');
});

it('says what you have, what is set aside, and when there will be enough', () => {
  const steel = stockRow('Steel', 14, { aside: 10, income: 2 });
  expect(freeStock(steel)).toBe(4);
  expect(shortageText(steel)).toBe('Needs 10 Steel: you have 4 free. +2\u00a0a\u00a0turn, ready in 3 turns.');
  expect(shortageText(stockRow('Iron', 9, { income: 3 }))).toBe('Needs 10 Iron: you have 9. +3\u00a0a\u00a0turn, ready in 1 turn.');
  // Nothing comes in: the core's hint says how to earn it.
  expect(shortageText(stockRow('Coal', 0, { hint: 'Bring a Coal deposit inside your borders.' }))).toBe('Needs 10 Coal: you have 0. Bring a Coal deposit inside your borders.');
});

it('keeps what a Peace takes this turn from new spending', () => {
  const owing = (held: number, reserve: number, aside = 0) => ({ ...stockRow('Iron', held, { aside }), peace_reserve: reserve });
  expect(freeStock(owing(10, 4))).toBe(6);
  expect(freeStock(owing(24, 4, 10))).toBe(COST);
  expect(freeStock(owing(12, 4, 10))).toBe(0);
  expect(materialShortage([owing(10, 4)], ['Iron'])).toMatch(/^Needs 10 Iron: you have 6 free\./);
  expect(materialShortage([owing(14, 4)], ['Iron'])).toBeNull();
});

it('names the first material that is short', () => {
  const stock = [stockRow('Machines', 12), stockRow('Munitions', 3, { income: 1 })];
  expect(materialShortage(stock, ['Machines'])).toBeNull();
  expect(materialShortage(stock, ['Machines', 'Munitions'])).toMatch(/^Needs 10 Munitions: you have 3\./);
});

it('reads the material out of a refusal', () => {
  expect(shortKind('Siege: needs 10 Iron: you have 4.')).toBe('Iron');
  expect(shortKind('Hamburg cannot start Musketman: Needs 10 Niter: you have 0.')).toBe('Niter');
  expect(shortKind('Needs more than 10 Niter: you have 4 free.')).toBe('Niter');
  expect(shortKind('Needs more Coal: your other buildings take 2 a turn.')).toBe('Coal');
  expect(shortKind('Needs a working Factory')).toBeNull();
});

it('new works need more of each input than the other works take, coming in or free above what works leave', () => {
  const niter = (held: number, over = {}) => inputShortage([stockRow('Niter', held, { hint: 'Trade for Niter.', ...over }), stockRow('Coal', 11)], ['Niter', 'Coal']);
  expect(niter(10)).toBe('Needs more than 10 Niter: you have 10 free. Your buildings only use Niter above 10. Trade for Niter.');
  expect(niter(11)).toBeNull();
  expect(niter(50, { keep: 100 })).toContain('Your buildings only use Niter above 100.');
  expect(niter(1, { keep: 0 })).toBeNull();
  expect(niter(0, { income: 1 })).toBeNull();
  // Steel made only from Iron in stock is not coming in.
  expect(niter(0, { income: 1, comes_in: 0 })).toMatch(/^Needs more than 10 Niter/);
  // What a build has set aside is not free.
  expect(niter(14, { aside: 10 })).toMatch(/^Needs more than 10 Niter: you have 4 free/);
  // Standing works take 2 a turn: 2 coming in is all theirs, whatever the net is, and so is 12 in stock.
  const taken = { works_take: 2 };
  expect(niter(12, taken)).toBe('Needs more Niter: your other buildings take 2 a turn. Your buildings only use Niter above 10. Trade for Niter.');
  expect(niter(13, taken)).toBeNull();
  expect(niter(0, { ...taken, income: [['Niter near Bern', 2], ['Made into Munitions', -2]] })).toMatch(/^Needs more Niter: your other/);
  expect(niter(0, { ...taken, income: [['Niter near Bern', 3], ['Made into Munitions', -3]] })).toBeNull();
  expect(inputShortage([stockRow('Niter', 0)], [])).toBeNull();
});
