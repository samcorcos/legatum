import { expect, it } from 'vitest';
import { goldNextTurn, goldParts, materialRow, needRows, offersWaiting } from './empireOverview';
import { FixtureClient } from './test/fixtureEngine';
import { stockRow } from './test/stockFixture';
import { turnFlowFixture } from './test/turnFlowFixture';
import { needsCloseMap, pendingDecisions, type PendingDecision } from './turnFlow';
import type { Order, PlayerView, StockpileView } from './types';
import { shortFor, stockpileChips } from './ui/SupplyChips';

const game = (): PlayerView => { const client = new FixtureClient(); client.load(JSON.stringify(turnFlowFixture())); return client.view(0); };
const iron = (over: Partial<StockpileView> = {}): StockpileView => ({ kind: 'Iron', revealed: true, held: 40, set_aside: 10, income: { total: 1, parts: [['Iron near Thun, with a Mine', 1]] }, coming: [1, 2], hint: '', ...over });
/** The game with that much Iron, also in the plan from which the engine works out what this turn's orders lead to. */
const withIron = (over: Partial<PlayerView> = {}): PlayerView => {
  const view = game(), own = iron();
  return { ...view, stockpiles: [own], stock_plan: { ...view.stock_plan!, rows: { Iron: own.income }, mines: [], payments: [], cities: [] }, ...over };
};

it('puts units that need orders in one row, and opens the one Return would', () => {
  const view = game(), list = pendingDecisions(view, []);
  const rows = needRows(view, list, null);
  expect(rows.map((r) => r.key.split('-')[0])).toEqual(['unit', 'city', 'research']);
  expect(rows[0]).toMatchObject({ title: '2 units need orders', count: 2 });
  expect(rows[0]!.decision).toBe(list[0]);
  expect(rows.reduce((n, r) => n + r.count, 0)).toBe(list.length);
});

it('keeps a broken order and a governor’s question in rows of their own', () => {
  const view = game(), [first] = pendingDecisions(view, []), city = view.cities.find((c) => c.owner === view.me)!;
  const broken: PendingDecision = { ...first!, issue: 'No path.', fix: 'Scout: No path.' } as PendingDecision;
  const rows = needRows(view, [broken, { kind: 'city', id: city.id, label: 'Idle' }, { kind: 'city', id: city.id + 1000, asks: true, label: 'The governor asks' }], null);
  expect(rows.map((r) => r.count)).toEqual([1, 1, 1]);
});

it('adds up the Gold of cities and of treaties, and leaves every other source its own name', () => {
  const view = game(), own = view.cities.find((c) => c.owner === view.me)!;
  const parts = goldParts(view, { total: 15, parts: [[own.name, 20], ['Switzerland: interest', 12], ['Treaty upkeep: Alliance with India', -8], ['Treaty upkeep: Alliance with Germany', -9], ['Roads', 0]] });
  expect(parts).toEqual([['Cities', 20], ['Switzerland: interest', 12], ['Treaty upkeep', -17]]);
});

it('counts a gift in next turn’s Gold, and not an offer that waits for its answer', () => {
  const view = game(), base = goldNextTurn(view, [], []).total;
  expect(base).toBe(view.economy.gold + view.economy.gold_per_turn.total);
  const offer = { type: 'ProposeTreaty', to: 1, treaty: 'Trade', gold: 30 } as unknown as Order;
  expect(goldNextTurn(view, [offer], []).total).toBe(base);
  expect(offersWaiting([offer], [])).toBe(true);
  const gift = { type: 'GiveGold', to: 1, amount: 5 } as unknown as Order, after = goldNextTurn(view, [gift], []);
  expect(after.total).toBe(base - 5);
  expect(after.parts.reduce((n, [, v]) => n + v, 0)).toBe(after.total);
});

it('adds a purchase of a material and takes off a sale, each once', () => {
  const view = withIron();
  expect(materialRow(view, [], [], 'Iron')).toEqual({ kind: 'Iron', now: 30, income: 1, trades: 0, later: 0, next: 31 });
  expect(materialRow(view, [{ type: 'MarketBuy', kind: 'Iron', amount: 10 }], [], 'Iron')).toMatchObject({ now: 30, trades: 10, later: 10, next: 41 });
  expect(materialRow(view, [{ type: 'MarketSell', kind: 'Iron', amount: 10 }], [], 'Iron')).toMatchObject({ now: 30, trades: -10, later: 0, next: 21 });
  // A refused order moves nothing.
  expect(materialRow(view, [{ type: 'MarketSell', kind: 'Iron', amount: 10 }], [{ index: 0, message: 'No.' }], 'Iron')).toMatchObject({ trades: 0, next: 31 });
});

it('takes off what a selling rule sells once, and shows what comes in as the top bar does', () => {
  const view = withIron(), row = view.market?.find((m) => m.kind === 'Iron') ?? game().market!.find((m) => m.kind === 'Iron')!;
  const open = { ...view, market: [{ ...row, blocked: null, can_sell: 30, standing: null }] } as PlayerView, rule = { type: 'SetSellAbove', kind: 'Iron', above: 10 } as Order;
  expect(materialRow(open, [rule], [], 'Iron')).toMatchObject({ now: 30, income: 1, trades: -20, next: 11 });
  // A rule from an earlier turn: the engine has already counted its sale.
  const standing = { ...open, market: [{ ...open.market![0]!, standing: { above: 10, offered: 20, sold: 20, gold: 5 } }], stockpiles: [iron({ coming: [-19, -18] })] } as PlayerView;
  expect(materialRow(standing, [], [], 'Iron')).toMatchObject({ trades: -20, next: 11 });
  const bar = stockpileChips(open, [rule]).find((c) => c.kind === 'Iron')!;
  expect(bar.income).toBe(materialRow(open, [rule], [], 'Iron').income);
});

it('leaves the Empire view only for what is done on the close map', () => {
  expect((['unit', 'promotion', 'siege'] as const).every((kind) => needsCloseMap({ kind, id: 1 }))).toBe(true);
  expect(needsCloseMap({ kind: 'air', id: 1 })).toBe(true);
  expect(needsCloseMap({ kind: 'city', id: 1 }) || needsCloseMap({ kind: 'research' }) || needsCloseMap({ kind: 'freeTechs' }) || needsCloseMap({ kind: 'diplomacy', id: 1, team: 2 })).toBe(false);
  expect(needsCloseMap({ kind: 'treasury', target: { kind: 'city', id: 1 } })).toBe(false);
  expect(needsCloseMap({ kind: 'treasury', target: { kind: 'unit', id: 1 } })).toBe(true);
});

it('keeps a unit’s place apart from its name, so a narrow row can drop the place alone', () => {
  const view = game(), units = pendingDecisions(view, []).filter((d) => d.kind === 'unit');
  const [row] = needRows(view, units, null);
  expect(row!.detail).toMatch(/^First: \S/);
  expect(row!.detail).not.toMatch(/ (?:in|near) /);
  expect(row!.place).toMatch(/^(?:in|near) /);
  expect(row!.spare).toBe(true);
});

it('says what each shortage is for, the worst first', () => {
  const view = game(), city = view.cities.find((c) => c.owner === view.me)!;
  const forge = { kind: 'Building', building: 'Forge' } as const;
  city.detail = { ...city.detail!, producing: null, production_queue: [forge], options: [{ ...city.detail!.options[0]!, item: forge, supply_needs: [{ kind: 'Steel', amount: 18 }], resource_blocker: 'Needs 18 Steel: you have 10.' }] };
  view.stockpiles = [...(view.stockpiles ?? []).filter((s) => s.kind !== 'Steel'), stockRow('Steel', 10)];
  const orders: Order[] = [{ type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Scout' } } as Order];
  const errors = [{ index: 0, message: 'Needs 20 Steel: you have 10.' }];
  expect(shortFor(view, orders, errors, 'Steel')).toEqual([
    { what: `${city.name}: buy Scout`, needs: 20, short: 10 }, { what: `${city.name}: build Forge`, needs: 18, short: 8 }]);
  expect(shortFor(view, orders, errors, 'Iron')).toEqual([]);
});

it('counts what an accepted Peace brings or takes: all of it at once, or its first turn', () => {
  const stock = withIron(), accept = { type: 'RespondToProposal', proposal: 7, accept: true } as Order;
  const offered = (concession: object): PlayerView => ({ ...stock, diplomacy: { ...stock.diplomacy, proposals: [{ id: 7, kind: 'Peace', from: 1, to: stock.team, proposer: 1, respond_by: 99, settlement: { cities: [], claims: [], concession } }] } } as unknown as PlayerView);
  const base = materialRow(stock, [], [], 'Iron'), due = { resource: { resource: 'Iron', amount: 6 } };
  for (const at_once of [true, false]) expect(materialRow(offered({ ...due, payer: 1, recipient: stock.me, at_once }), [accept], [], 'Iron')).toMatchObject({ trades: base.trades + 6, next: base.next + 6 });
  for (const at_once of [true, false]) expect(materialRow(offered({ ...due, payer: stock.me, recipient: 1, at_once }), [accept], [], 'Iron'), `you pay, at once: ${at_once}`).toMatchObject({ trades: base.trades - 6, next: base.next - 6 });
  // Not before it is accepted, not for another empire, and not for another material.
  expect(materialRow(offered({ ...due, payer: 1, recipient: stock.me, at_once: true }), [], [], 'Iron')).toEqual(base);
  expect(materialRow(offered({ ...due, payer: 1, recipient: 2, at_once: true }), [accept], [], 'Iron')).toEqual(base);
  expect(materialRow(offered({ payer: 1, recipient: stock.me, resource: { resource: 'Coal', amount: 6 }, at_once: true }), [accept], [], 'Iron')).toEqual(base);
});
