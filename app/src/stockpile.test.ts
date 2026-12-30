// Costs in materials, and the words for having too little (#4200).
import { expect, it } from 'vitest';
import { costText, freeStock, materialShortage, shortKind, shortageText } from './stockpile';
import { stockRow } from './test/stockFixture';

it('writes a cost as 10 of each material', () => {
  expect(costText([])).toBeNull();
  expect(costText(['Iron'])).toBe('10 Iron');
  expect(costText(['Microchips', 'Munitions'])).toBe('10 Microchips · 10 Munitions');
});

it('says what you have, what is set aside, and when there will be enough', () => {
  const steel = stockRow('Steel', 14, { aside: 10, income: 2 });
  expect(freeStock(steel)).toBe(4);
  expect(shortageText(steel)).toBe('Needs 10 Steel: you have 14, with 10 set aside for builds in progress. +2 a turn, ready in 3 turns.');
  expect(shortageText(stockRow('Iron', 9, { income: 3 }))).toBe('Needs 10 Iron: you have 9. +3 a turn, ready in 1 turn.');
  // Nothing comes in: the core's hint says how to earn it.
  expect(shortageText(stockRow('Coal', 0, { hint: 'Bring a Coal deposit inside your borders.' }))).toBe('Needs 10 Coal: you have 0. Bring a Coal deposit inside your borders.');
});

it('names the first material that is short', () => {
  const stock = [stockRow('Machines', 12), stockRow('Munitions', 3, { income: 1 })];
  expect(materialShortage(stock, ['Machines'])).toBeNull();
  expect(materialShortage(stock, ['Machines', 'Munitions'])).toMatch(/^Needs 10 Munitions: you have 3\./);
});

it('reads the material out of a refusal', () => {
  expect(shortKind('Siege: needs 10 Iron: you have 4.')).toBe('Iron');
  expect(shortKind('Hamburg cannot start Musketman: Needs 10 Niter: you have 0.')).toBe('Niter');
  expect(shortKind('Needs a working Factory')).toBeNull();
});
