import { expect, it } from 'vitest';
import { goldLedger } from '../market';
import { pendingSpend } from './productionPurchases';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient } from '../test/fixtureEngine';
import { marketState } from '../test/marketState';
import type { Order, ProductionItem } from '../types';

const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
const science: ProductionItem = { kind: 'Project', project: 'Science' };
const roads: ProductionItem = { kind: 'Building', building: 'Roadworks' };
const build = (item: ProductionItem): Order => ({ type: 'SetProduction', city: 0, item });
const queue = (...items: ProductionItem[]): Order => ({ type: 'SetProductionQueue', city: 0, queue: items });
const iron: Order = { type: 'SetStandingBuy', kind: 'Iron', rule: { keep: 1, price: 6 } };

function game(producing: ProductionItem | null = null, treasury = 21) {
  const client = new FixtureClient();
  client.load(coreFixture(marketState({ faction: 'Athens', rivalHuman: true, change(s) {
    s.cities[0]!.name = 'Athens';
    s.cities[0]!.producing = producing;
    s.players[0]!.gold = treasury;
    s.players[0]!.stock!.Iron = 0;
  } })));
  const view = client.view(0);
  const ledger = (...orders: Order[]) => goldLedger(view, orders, client.validate(0, orders));
  function play(...orders: Order[]) {
    expect(client.validate(0, orders)).toEqual([]);
    client.endTurn({ 0: orders });
    return client.view(0).economy.gold;
  }
  return { client, view, ledger, play };
}

it('19 Production in Athens covers the Iron purchase this turn, until the project is withdrawn (#5175)', () => {
  const { view, ledger, play } = game();
  expect(ledger()).toEqual({ ...view.economy.gold_per_turn, purchases: 0, sales: 0 });
  expect(ledger(iron).total).toBe(-2);
  const plan = ledger(iron, build(gold));
  expect(plan.parts).toContainEqual(['Iron purchases', -5]);
  expect(plan.parts).toContainEqual(['Athens', 5]);
  expect(plan.total).toBe(2);
  expect(ledger(iron).total).toBe(-2);
  expect(play(iron, build(gold))).toBe(23);
  const control = game();
  expect(control.ledger(iron, build(roads)).total).toBe(-2);
  expect(control.play(iron, build(roads))).toBe(19);
});

it.each<[string, ProductionItem | null, Order, number]>([
  ['replace a build', roads, build(gold), 7],
  ['keep a running project', gold, build(gold), 7],
  ['clear a project', gold, queue(), 3],
  ['replace a project', gold, build(roads), 3],
  ['leave a project in the queue', null, queue(roads, gold), 3],
  ['convert Science to Gold after the last technology', null, build(science), 4],
])('%s', (_, start, order, income) => {
  const { ledger, play } = game(start);
  expect(ledger(order).total).toBe(income);
  expect(play(order)).toBe(21 + income);
});

it('a refused switch leaves the Gold project running', () => {
  const { client, view, ledger } = game(gold);
  const refused = build({ kind: 'Building', building: 'MunitionsWorks' });
  expect(client.validate(0, [refused])).toHaveLength(1);
  expect(ledger(refused)).toEqual(ledger());
  expect(goldLedger(view, [refused], [])).toEqual(ledger());
  client.endTurn({ 0: [refused] });
  expect(client.view(0).economy.gold).toBe(28);
});

it('buying the active build starts the next project immediately', () => {
  const { ledger, play, view } = game(null, 6200);
  const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
  const buy: Order = { type: 'BuyItem', city: 0, item: granary };
  const price = view.cities[0]!.detail!.options.find(o => o.item.kind === 'Building' && o.item.building === 'Granary')!.buy_cost!;
  expect(ledger(queue(granary, gold), buy).total).toBe(7);
  expect(play(queue(granary, gold), buy)).toBe(6200 - price + 7);
});

it('a host without a forecast keeps its original breakdown', () => {
  const { view, ledger } = game();
  delete view.economy.gold_forecast;
  expect(ledger(build(gold))).toEqual(ledger());
});

it('a project can pay for next turn’s standing purchase, but never this turn’s', () => {
  const reserve = game().view.stock_plan!.gold!.reserve;
  const { view, ledger, play, client } = game(null, reserve);
  const coming = (item: ProductionItem) => pendingSpend(view, [iron, build(item)]).forecast().find(s => s.kind === 'Iron')!.coming;
  expect(ledger(iron, build(gold)).purchases).toBe(0);
  expect(coming(roads).slice(0, 2)).toEqual([0, 0]);
  expect(coming(gold).slice(0, 2)).toEqual([0, 1]);
  expect(play(iron, build(gold))).toBe(reserve + 7);
  client.endTurn({});
  expect(client.view(0).stockpiles!.find(s => s.kind === 'Iron')!.held).toBe(1);
});

it.each<[string, Order[]]>([
  ['alone', []],
  ['with another city starting Gold', [build(gold)]],
  ['with a Scout purchase', [{ type: 'BuyItem', city: 1, item: { kind: 'Unit', unit: 'Scout' } }]],
  ['with a Granary purchase', [{ type: 'BuyItem', city: 1, item: { kind: 'Building', building: 'Granary' } }]],
])('taking a city back ends its governor’s project %s', (_, extra) => {
  const client = new FixtureClient();
  const state = marketState({ faction: 'Athens', rivalHuman: true, change(s) {
    Object.assign(s.players[0]!, { provinces: {
      hand_run: [0], provinces: [{ id: 0, name: 'Attica', focus: 'Balanced', cities: [1] }], next_id: 1,
    } });
    Object.assign(s.cities[1]!, { owner: 0, founder: 0, isCapital: false, producing: gold, governor_pick: gold, buildings: ['Workshop', 'Forge'] });
    s.tileCity.forEach((id, i) => { if (id === 1) s.owner[i] = 0; });
    s.units = s.units.filter(u => u.owner !== 1);
  } });
  client.load(coreFixture(state));
  const view = client.view(0), orders: Order[] = [{ type: 'RunByHand', city: 1 }];
  orders.push(...extra);
  expect(client.validate(0, orders)).toEqual([]);
  const city = view.cities.find(c => c.id === 1)!;
  expect(city.detail!.governed).toBe(true);
  expect(city.detail!.yields.total.gold).toBeGreaterThan(city.detail!.idle_yields!.total.gold);
  const forecast = goldLedger(view, orders, []);
  const afterPurchases = pendingSpend(view, orders).gold;
  client.endTurn({ 0: orders });
  expect(forecast.total).toBe(client.view(0).economy.gold - afterPurchases);
});
