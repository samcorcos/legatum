// @vitest-environment happy-dom
import { goalCitiesFixture } from '../test/goalCitiesFixture';
import { plannedGrowth } from '../citiesOverview';
import { viewFromFixture } from '../test/fixtureEngine';
import { improvementCity } from '../test/improvementsFixture';
import { expect, it } from 'vitest';
import { productionAdvice } from './productionAdvice';
import type { PlayerView, ProductionOption } from '../types';

const total = { food: 4, production: 3, gold: 0, science: 0 };
const yields = { total, sources: [{ label: 'Hills', yields: total }], worked: [], focus: 'Balanced' as const, focus_reason: '' };
const mine = { item: { kind: 'Improvement', improvement: 'Mine', tile: { q: 1, r: 0 } },
  improvement: { gain: { ...total, food: 0, production: 1 } }, turns: 7 } as ProductionOption;
const facts = { view: { players: [], research: { unlocks: [] } } as unknown as PlayerView, cityId: 1, orders: [], surplus: 2, yields, idle: yields,
  options: [mine], queue: [], producing: null, turns: null, warning: null };

it('distinguishes a tile gain from total city production and respects the queue', () => {
  const advice = productionAdvice(facts);
  expect(advice.why).toContain('3 Production');
  expect(advice.pick?.text).toContain('That tile gains 1 Production');
  expect(productionAdvice({ ...facts, queue: [mine.item] }).pick).toBeUndefined();
  expect(productionAdvice({ ...facts, options: [] }).pick).toBeUndefined();
});

it('uses the Piraeus city gain for equally quick builds and skips a Mine that adds nothing here', () => {
  const workshop = { item: { kind: 'Building', building: 'Workshop' }, turns: 7, gain: { total } } as ProductionOption;
  const coal = { ...mine, improvement: { ...mine.improvement!, gain: total }, gain: { total: { ...total, production: 4 } } };
  const pick = productionAdvice({ ...facts, options: [workshop, coal] }).pick;
  expect(pick?.text).toContain('Mine');
  expect(pick?.text).toContain('the city would make 4 more Production');
  coal.gain.total.production = 0;
  expect(productionAdvice({ ...facts, options: [coal] }).pick).toBeUndefined();
});

it('reports a stall and skips options missing supplies', () => {
  const result = productionAdvice({ ...facts, warning: 'No room', options: [{ ...mine, resource_blocker: 'Needs Iron' }] });
  expect(!result.tomb && result.warning).toBe('No room');
  expect(result.pick).toBeUndefined();
});

it('explains Egypt and uses the food preview', () => {
  const result = productionAdvice({ ...facts, faction: 'Egypt' });
  expect(result.why).toContain('Food');
  expect(result.pick).toBeUndefined();
});

it('skips purchases for this city and explains a waiting build', () => {
  const bought = { type: 'BuyItem' as const, city: 1, item: mine.item };
  expect(productionAdvice({ ...facts, orders: [bought] }).pick).toBeUndefined();
  expect(productionAdvice({ ...facts, orders: [{ ...bought, city: 2 }] }).pick).toBeDefined();
  const waiting = productionAdvice({ ...facts, queue: [{ kind: 'Unit', unit: 'Scout' }] });
  expect(waiting.keep).toContain('Scout');
});

it('compares gains for equally quick tiles and explains Grow as an ongoing choice', () => {
  const better = { ...mine, improvement: { ...mine.improvement!, gain: { ...total, production: 2 } } };
  expect(productionAdvice({ ...facts, options: [mine, better] }).pick?.gain).toBe(2);
  const grow = productionAdvice({ ...facts, faction: 'Egypt', producing: { kind: 'Project', project: 'Grow' }, options: [better] });
  expect(grow.why).toContain('2 per turn');
  expect(grow.keep).toContain('population growth');
  expect(grow.pick?.text).toContain('Food');
});

it('compares a Workshop to the engine’s idle forecast and ignores a pending purchase', () => {
  const view = viewFromFixture(improvementCity(), 0);
  const city = view.cities.find(c => c.owner === view.me)!;
  const d = city.detail!;
  const workshop = d.options.find(o => o.item.kind === 'Building' && o.item.building === 'Workshop')!;
  const after = view.research.unlocks.find(u => u.item.kind === 'Building' && u.item.building === 'Workshop')!.cities!.find(c => c.city === city.id)!;
  const idle = d.idle_yields ?? d.yields;
  const input = { ...facts, view, cityId: city.id, yields: d.yields, idle, options: [workshop] };
  const result = productionAdvice(input);
  const gain = after.yields_after.total.production - idle.total.production;
  expect(result.pick?.text).toContain(gain + ' more Production');
  expect(result.pick?.turns).toBe(workshop.turns);
  expect(productionAdvice({ ...input, orders: [{ type: 'BuyItem', city: city.id, item: workshop.item }] }).pick).toBeUndefined();
});

it('respects active, queued and paused Royal Tomb work in Egypt', () => {
  const view = viewFromFixture(goalCitiesFixture('egyptWork').fixture, 0);
  const city = view.cities.find(c => c.owner === view.me && c.detail?.producing?.kind === 'Building')!;
  const plan = plannedGrowth(view, city, []);
  const input = { ...facts, view, cityId: city.id, faction: 'Egypt' as const, producing: plan.producing,
    yields: plan.planned, surplus: plan.surplus, turns: plan.turns };
  expect(plan.planned.total.production).toBe(0);
  const answer = productionAdvice(input);
  expect(answer.why).toContain('Royal Tomb');
  expect(answer.keep).toContain('Granary');
  expect(answer.pick).toBeUndefined();
  expect(productionAdvice({ ...input, producing: null }).keep).not.toContain('Choose one');
  expect(productionAdvice({ ...input, turns: 1 }).keep).toContain('still finishes');
  const tomb = (build: boolean) => ({ type: 'Action' as const, action: { action: 'Tomb' as const, build } });
  expect(productionAdvice({ ...input, orders: [tomb(false)] }).why).not.toContain('Royal Tomb');
  const idle = viewFromFixture(goalCitiesFixture('egyptIdle').fixture, 0);
  expect(productionAdvice({ ...input, view: idle, orders: [tomb(true)] }).why).toContain('Royal Tomb');
});

it.each(['egyptWork', 'egyptPaused'] as const)('reports a purchase before the build forecast in %s', mode => {
  const view = viewFromFixture(goalCitiesFixture(mode).fixture, 0);
  const city = view.cities.find(c => c.owner === view.me && c.detail?.producing?.kind === 'Building')!;
  const plan = plannedGrowth(view, city, []);
  const item = plan.producing!;
  const buy = { type: 'BuyItem' as const, city: city.id, item };
  const input = { ...facts, view, cityId: city.id, faction: 'Egypt' as const, producing: item,
    yields: plan.planned, surplus: plan.surplus, turns: plan.turns, orders: [buy] };
  expect(productionAdvice(input).keep).toContain('Royal Granary with Gold. It arrives when the turn ends');
  expect(productionAdvice({ ...input, producing: null, queue: [item] }).keep).toContain('bought');
  expect(productionAdvice({ ...input, orders: [{ ...buy, city: city.id + 1 }] }).keep).not.toContain('bought');
  expect(productionAdvice({ ...input, orders: [{ ...buy, item: mine.item }] }).keep).not.toContain('bought');
});

it('recognizes a fully funded queue head while the tomb takes new Food', () => {
  const view = viewFromFixture(goalCitiesFixture('egyptWork').fixture, 0);
  const city = view.cities.find(c => c.owner === view.me && c.detail)!;
  const option = city.detail!.options.find(o => o.item.kind === 'Unit' && !o.resource_blocker && !o.no_room)!;
  const input = { ...facts, view, cityId: city.id, faction: 'Egypt' as const, queue: [option.item], options: [] };
  option.production_stored = option.cost;
  expect(productionAdvice(input).keep).toContain('still finishes');
  option.production_stored--;
  expect(productionAdvice(input).keep).toContain('waits');
  option.production_stored++;
  option.resource_blocker = 'Needs Iron';
  expect(productionAdvice(input).keep).toContain('waits');
});
