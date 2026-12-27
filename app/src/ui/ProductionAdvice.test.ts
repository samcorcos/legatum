// @vitest-environment happy-dom
import { expect, it } from 'vitest';
import { productionAdvice } from './ProductionAdvice';
import type { PlayerView, ProductionOption } from '../types';

const total = { food: 4, production: 3, gold: 0, science: 0 };
const yields = { total, sources: [{ label: 'Hills', yields: total }], worked: [], focus: 'Balanced' as const, focus_reason: '' };
const mine = { item: { kind: 'Improvement', improvement: 'Mine', tile: { q: 1, r: 0 } },
  improvement: { gain: { ...total, food: 0, production: 1 } }, turns: 7 } as ProductionOption;
const facts = { view: { research: { unlocks: [] } } as unknown as PlayerView, cityId: 1, yields, idle: yields,
  options: [mine], queue: [], producing: null, turns: null, warning: null };

it('distinguishes a tile gain from total city production and respects the queue', () => {
  const advice = productionAdvice(facts);
  expect(advice.why).toContain('3 Production');
  expect(advice.pick?.text).toContain('That tile gains 1 Production');
  expect(productionAdvice({ ...facts, queue: [mine.item] }).pick).toBeUndefined();
  expect(productionAdvice({ ...facts, options: [] }).pick).toBeUndefined();
});

it('reports a stall and skips options missing supplies', () => {
  const result = productionAdvice({ ...facts, warning: 'No room', options: [{ ...mine, resource_blocker: 'Needs Iron' }] });
  expect(result.warning).toBe('No room');
  expect(result.pick).toBeUndefined();
});

it('explains Egypt and uses the food preview', () => {
  const result = productionAdvice({ ...facts, faction: 'Egypt' });
  expect(result.why).toContain('Food');
  expect(result.pick).toBeUndefined();
});
