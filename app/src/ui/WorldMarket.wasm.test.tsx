// @vitest-environment happy-dom
// The world market tab against the real engine: its forecasts are what the turn then does, a short order is never
// silent, and the report's button opens the ticket on what is still missing.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { treeTechs } from '../data';
import { formatEvents, contextFromViews, groupLines } from '../format';
import { freeExportableResource, freeGold, mutuallyRevealedResources } from '../deals';
import { buyForecasts, goldFor, goldLedger, handOrder, howToGet, marketPrice, priceText, sellable, sellingNow, shortReason, shrunkPurchase, suggestedLimit } from '../market';
import { answerDecision } from '../notice';
import { requestReady } from '../turnReady';
import { useGame } from '../store';
import { fromOffset } from '../hex';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient, spawnUnit } from '../test/fixtureEngine';
import type { MState } from '../test/fixtureState';
import { marketState } from '../test/marketState';
import type { Order, PlayerView } from '../types';
import { CityPanel } from './CityPanel';
import { DecisionNotice } from './DecisionNotice';
import { DiplomacyPanel } from './DiplomacyPanel';
import { EndTurnConfirmation } from './EndTurnConfirmation';
import { pendingSpend } from './productionPurchases';
import { stockpileChips } from './SupplyChips';
import { MarketAlerts } from './TradeAlerts';
import { WorldMarket } from './WorldMarket';

let host: HTMLDivElement, root: Root, client: FixtureClient;

function Screen() {
  const s = useGame();
  return <WorldMarket view={s.views![0]!} orders={s.orders[0]!} errors={s.errors[0]!} />;
}
/** The rivals are human here, so they trade only when a test gives them orders: an AI empire would move the price. */
function open(options: Parameters<typeof marketState>[0] = {}): PlayerView {
  client = new FixtureClient();
  client.load(coreFixture(marketState({ rivalHuman: true, ...options })));
  const view = client.view(0);
  useGame.setState({ ...useGame.getInitialState(), client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  act(() => root.render(<Screen />));
  return view;
}
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

const orders = (): Order[] => useGame.getState().orders[0]!;
const text = () => host.textContent!.replace(/\u00a0/g, ' ');
const button = (name: string | RegExp) => [...host.querySelectorAll('button')].find((b) => (typeof name === 'string' ? b.textContent!.trim() === name : name.test(b.textContent!)))!;
const click = (el: Element) => act(() => { el.dispatchEvent(new MouseEvent('click', { bubbles: true })); });
const submit = () => act(() => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
const type = (label: string, value: string) => {
  const input = host.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, value);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
};
const pick = (kind: string) => click(host.querySelector(`[data-testid=market-row-${kind}]`)!);
const forecast = () => host.querySelector('[data-testid=market-forecast]')!.textContent!.replace(/\u00a0/g, ' ').trim();
const report = (before: PlayerView, turn: Record<number, Order[]>) => {
  const { events } = client.endTurn(turn);
  const after = client.view(0);
  return { after, events, lines: formatEvents(events, contextFromViews(before, after)).filter((l) => /Machines|Iron/.test(l.text)) };
};

describe('buying', () => {
  it('says the cost and the limit first, and the turn then does what it said', () => {
    const before = open();
    pick('Machines');
    type('Machines to buy', '40');
    const cost = Number(/about ([\d,]+) Gold/.exec(forecast())![1]!.replace(/,/g, ''));
    const limit = suggestedLimit(cost, 6_200);
    expect(forecast()).toBe(`Buys 40 Machines for about ${cost.toLocaleString('en-US')} Gold, at most ${limit.toLocaleString('en-US')} Gold. You may get fewer if other empires buy too or your Gold runs short.`);
    expect(text()).toContain('Arrives next turn.');
    expect(host.querySelectorAll('.btn.primary')).toHaveLength(1);
    submit();
    expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Machines', amount: 40, max_gold: limit }]);
    expect(useGame.getState().errors[0]).toEqual([]);
    expect(text()).toContain('Ordered: 40 Machines');
    const { after, lines } = report(before, { 0: orders() });
    expect(lines.map((l) => l.text)).toContain(`You bought 40 Machines for ${cost} Gold`);
    expect(after.stockpiles!.find((s) => s.kind === 'Machines')!.held).toBe(44);
  });

  it('"Get all" sets the limit to all the Gold you have free', () => {
    const view = open();
    pick('Machines');
    type('Machines to buy', '40');
    click(button('Get all 40'));
    submit();
    expect(handOrder(orders(), 'Machines')).toMatchObject({ max_gold: goldFor(view, [], 'Machines') });
    expect(useGame.getState().errors[0]).toEqual([]);
  });

  it('takes a limit above the Gold you have free, and groups the figures you are not typing', () => {
    open();
    pick('Machines');
    type('Machines to buy', '10');
    type('Most Gold you’ll pay', '9,000');
    // The browser must not refuse the form by itself: it did, silently, for a figure above the box's `max`.
    expect(host.querySelector('form')!.checkValidity()).toBe(true);
    expect(host.querySelector<HTMLInputElement>('input[aria-label="Most Gold you’ll pay"]')!.value).toBe('9,000');
    // Focus selects the whole figure, so typing replaces it.
    const box = host.querySelector<HTMLInputElement>('input[aria-label="Most Gold you’ll pay"]')!;
    act(() => box.focus());
    expect([box.value, box.selectionStart, box.selectionEnd]).toEqual(['9000', 0, 4]);
    act(() => box.blur());
    expect(box.value).toBe('9,000');
    click(button('Buy 10 Machines'));
    expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Machines', amount: 10, max_gold: 9_000 }]);
    expect(useGame.getState().errors[0]).toEqual([]);
  });

  it('says so before ordering when the limit is too low for all of it, and says it again in the report', () => {
    const before = open();
    pick('Machines');
    type('Machines to buy', '100');
    type('Most Gold you’ll pay', '1000');
    const expected = Number(/only about ([\d,]+) of the 100 Machines\. All 100 cost about [\d,]+ Gold, and your limit is 1,000 Gold\./.exec(forecast())![1]);
    expect(expected).toBeGreaterThan(0);
    expect(button(`Buy about ${expected} Machines`)).toBeTruthy();
    const [plan] = buyForecasts(before, [{ type: 'MarketBuy', kind: 'Machines', amount: expected, max_gold: 1000 }]);
    expect(text()).toContain(`now, ${priceText(plan!.priceAfter)} after your order`);
    submit();
    expect(text()).toContain(`Ordered: about ${expected} of 100 Machines, for at most 1,000 Gold`);
    expect(host.querySelector('[data-testid=market-row-Machines]')!.textContent).toContain(`Buying about ${expected} of 100`);
    const { lines } = report(before, { 0: orders() });
    const line = lines.find((l) => l.weight === 2)!;
    expect(line.text).toMatch(new RegExp(`^You got only ${expected} of 100 Machines for \\d+ Gold: all 100 cost more than your limit of 1000 Gold\\.$`));
    expect(line).toMatchObject({ tone: 'bad', buyMore: { kind: 'Machines', amount: 100 - expected } });
    act(() => useGame.setState({ orders: [[]], marketDraft: { ...line.buyMore!, side: 'buy' } }));
    expect(host.querySelector<HTMLInputElement>('input[aria-label="Machines to buy"]')!.value).toBe(String(100 - expected));
    submit();
    expect(orders()).toMatchObject([{ type: 'MarketBuy', amount: 100 - expected }]);
    expect(useGame.getState().marketDraft).toEqual({ kind: 'Machines' });
    expect(text()).toContain(`Ordered: ${100 - expected} Machines`);
  });

  it('counts the Gold for leaving an Alliance, and says what the Gold left is', () => {
    const view = open({ change: (s) => { s.players[0]!.gold = 2_000; } });
    const buy: Order = { type: 'MarketBuy', kind: 'Machines', amount: 40, max_gold: 1_900 };
    const leave: Order = { type: 'BreakTreaty', with: 1, agreement: 'Security' };
    const alone = buyForecasts(view, [buy])[0]!;
    const fee = { ...view, diplomacy: { ...view.diplomacy, actions: [{ order: leave, cost: 1_800 }] } } as unknown as PlayerView;
    const cut = buyForecasts(fee, [leave, buy])[0]!;
    expect(cut.budget).toBe(alone.budget - 1_800);
    expect(cut.filled).toBeLessThan(alone.filled);
    // Not the limit, which is higher than the Gold that will be left.
    expect(cut.cause).not.toBe('limit');
    expect(shortReason({ ...cut, cause: 'gold' })).toContain(`you will have about ${cut.budget} Gold to spend.`);
    expect(shortReason({ ...cut, filled: 0, cost: 90, cause: 'limit', order: { ...buy, amount: 1, max_gold: 50 } })).toBe('You will get no Machines. It costs about 90 Gold, and your limit is 50 Gold.');
  });

  it('takes a limit far above your Gold, but none the engine can’t read', () => {
    open();
    pick('Iron');
    type('Iron to buy', '10');
    type('Most Gold you’ll pay', '2147483648');
    expect(text()).toContain('Enter at most 2,147,483,647 Gold.');
    expect(host.querySelector<HTMLButtonElement>('button[type=submit]')!.disabled).toBe(true);
    submit();
    expect(orders()).toEqual([]);
    type('Most Gold you’ll pay', '2147483647');
    submit();
    expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Iron', amount: 10, max_gold: 2_147_483_647 }]);
    expect(client.validate(0, orders())).toEqual([]);
  });

  it('says which order holds the Gold when none is free', () => {
    open({ change: (s) => { s.players[0]!.gold = 500; } });
    act(() => useGame.setState({ orders: [[{ type: 'MarketBuy', kind: 'Machines', amount: 10, max_gold: 500 }]] }));
    pick('Iron');
    expect(text()).toContain('You have no Gold free. Lower the 500 Gold limit on your order for 10 Machines.');
    // Gold already given away is not freed by a lower limit.
    act(() => useGame.setState({ orders: [[{ type: 'GiveGold', to: 1, amount: 500 }, ...orders()]] }));
    expect(text()).toContain('You have no Gold free to spend.');
  });

  // Ten Iron cost 51 Gold: with exactly that left at the end of the turn all ten arrive, with one less only nine.
  it.each<[string, { units: number; finishing?: boolean; buys?: boolean; disband?: number }]>([
    ['a second unit, still free, finishing', { units: 1, finishing: true }],
    ['a third unit finishing', { units: 2, finishing: true }],
    ['a second unit, still free, bought', { units: 1, buys: true }],
    ['a fourth unit bought', { units: 3, buys: true }],
    ['two of three units disbanded', { units: 3, disband: 2 }],
    ['one unit disbanded while another finishes', { units: 3, finishing: true, disband: 1 }],
  ])('forecasts the upkeep the turn really charges: %s', (_, { units, finishing, buys, disband = 0 }) => {
    const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
    const start = (gold: number) => {
      const view = open({ change: (s) => {
        s.players[0]!.gold = gold;
        const home = s.cities[0]!;
        // The capital's Spearman is the first.
        for (let i = 1; i < units; i++) spawnUnit(s, 0, 'Spearman', { q: home.pos.q + 1 + i, r: home.pos.r }, false);
        if (finishing) Object.assign(home, { producing: spearman, prod: 5_000 });
      } });
      const list: Order[] = [{ type: 'MarketBuy', kind: 'Iron', amount: 10, max_gold: 51 }];
      if (buys) list.push({ type: 'BuyItem', city: view.cities.find((c) => c.owner === 0)!.id, item: spearman });
      view.units.filter((u) => u.owner === 0 && u.military).slice(-disband || Infinity).forEach((u) => list.push({ type: 'DisbandUnit', unit: u.id }));
      expect(client.validate(0, list)).toEqual([]);
      return { view, list, forecast: buyForecasts(view, list)[0]! };
    };
    const rich = 3_000, needed = rich - start(rich).forecast.budget + 51;
    for (const [gold, filled] of [[needed, 10], [needed - 1, 9]] as const) {
      const { view, list, forecast: f } = start(gold);
      expect(f).toMatchObject({ budget: gold === needed ? 51 : 50, filled });
      expect(report(view, { 0: list }).events.find((e) => e.type === 'MarketBought')).toMatchObject({ filled });
    }
  });

  it('counts upkeep: an order the Gold covers now can still be cut short at the end of the turn', () => {
    const before = open({ change: (s) => {
      s.players[0]!.gold = 51;
      for (let i = 0; i < 16; i++) spawnUnit(s, 0, 'Spearman', { q: s.cities[0]!.pos.q + 2 + (i % 4), r: s.cities[0]!.pos.r - 2 + Math.floor(i / 4) }, false);
    } });
    const net = before.economy.gold_per_turn.total;
    expect(net).toBeLessThan(0);
    const left = 51 + net;
    pick('Iron');
    type('Iron to buy', '10');
    type('Most Gold you’ll pay', '51');
    expect(forecast()).toMatch(new RegExp(`^You will get only about \\d of the 10 Iron\\. All 10 cost about 51 Gold, and you will have about ${left} Gold after this turn’s upkeep\\.$`));
    const expected = Number(/about (\d)/.exec(forecast())![1]);
    expect(expected).toBeLessThan(10);
    submit();
    expect(client.validate(0, orders())).toEqual([]);
    const { events } = report(before, { 0: orders() });
    expect(events.find((e) => e.type === 'MarketBought')).toMatchObject({ asked: 10, filled: expected });
  });

  // Science becomes Gold once every technology is known, until an order takes it, and a Gold project ends with its city's next build.
  it.each<[string, (s: MState) => void, (city: number) => Order, number]>([
    ['Recursive AI again takes the Science', () => {}, () => ({ type: 'SetResearch', tech: 'RecursiveAi' }), -1],
    ['Science becomes Food instead', () => {}, () => ({ type: 'SetScienceConversion', to: 'Food' }), -1],
    ['a city leaves its Gold project', (s) => { s.cities[0]!.producing = { kind: 'Project', project: 'Gold' }; }, (city) => ({ type: 'SetProduction', city, item: { kind: 'Building', building: 'Walls' } }), -1],
    ['a city starts a Gold project', () => {}, (city) => ({ type: 'SetProduction', city, item: { kind: 'Project', project: 'Gold' } }), 1],
  ])('counts what this turn’s orders do to its income: %s', (_, change, order, sign) => {
    const start = (gold: number) => {
      const view = open({ techs: treeTechs(true), change: (s) => { s.players[0]!.gold = gold; s.players[0]!.stock!.Microchips = 20; s.cities[0]!.buildings.push('Library', 'University'); change(s); } });
      const buy: Order = { type: 'MarketBuy', kind: 'Iron', amount: 10, max_gold: 51 };
      const list = [buy, order(view.cities.find((c) => c.owner === 0)!.id)];
      expect(client.validate(0, list)).toEqual([]);
      return { view, list, forecast: buyForecasts(view, list)[0]!, alone: buyForecasts(view, [buy])[0]! };
    };
    const rich = start(3_000), needed = 3_000 - rich.forecast.budget + 51;
    expect(Math.sign(rich.forecast.budget - rich.alone.budget)).toBe(sign);
    for (const [gold, filled] of [[needed, 10], [needed - 1, 9]] as const) {
      const { view, list, forecast: f } = start(gold);
      expect(f).toMatchObject({ budget: gold === needed ? 51 : 50, filled });
      if (sign < 0) {
        const none = { orders: [list[0]!], errors: [] };
        expect(shrunkPurchase(view, none, { orders: list, errors: [] })).toBe(filled === 10 ? null : 'Your order for 10 Iron will now get only about 9, because less Gold is left.');
      }
      expect(report(view, { 0: list }).events.find((e) => e.type === 'MarketBought')).toMatchObject({ filled });
    }
  });

  it('pays for purchases one material after another, Iron first', () => {
    const before = open();
    const plan: Order[] = [{ type: 'MarketBuy', kind: 'Machines', amount: 100, max_gold: 3000 }, { type: 'MarketBuy', kind: 'Iron', amount: 200, max_gold: 6000 }];
    const [iron, machines] = buyForecasts(before, plan);
    expect([iron!.order.kind, machines!.order.kind]).toEqual(['Iron', 'Machines']);
    expect(machines!.budget).toBeLessThan(6_200);
    const { events } = report(before, { 0: plan });
    for (const f of [iron!, machines!]) expect(events.find((e) => e.type === 'MarketBought' && e.kind === f.order.kind)).toMatchObject({ filled: f.filled });
  });

  it('"Get all 100", then a building: the order stays, a notice says what it now gets, and the turn does that', () => {
    const before = open({ change: (s) => { s.players[0]!.gold = 3_700; } });
    pick('Machines');
    type('Machines to buy', '100');
    click(button('Get all 100'));
    submit();
    expect(useGame.getState().notice).toBeNull();
    const option = before.cities.find((c) => c.owner === 0)!.detail!.options.filter((o) => o.item.kind === 'Building' && !o.buy_blocker && (o.buy_cost ?? 0) > 100).sort((a, b) => a.buy_cost! - b.buy_cost!)[0]!;
    act(() => useGame.getState().editOrders((os) => [...os, { type: 'BuyItem', city: 0, item: option.item }]));
    expect(orders()).toHaveLength(2);
    expect(useGame.getState().errors[0]).toEqual([]);
    const expected = buyForecasts(before, orders())[0]!.filled;
    expect(expected).toBeLessThan(100);
    expect(useGame.getState().notice!.text).toBe(`Your order for 100 Machines will now get only about ${expected}, because less Gold is left.`);
    // This Turn and the End Turn check say the same, and lead to the order.
    act(() => root.render(<><MarketAlerts view={before} orders={orders()} errors={[]} /><EndTurnConfirmation onConfirm={() => {}} /></>));
    expect(host.querySelector('[data-testid=market-alerts]')!.textContent).toContain(`Buying about ${expected} of 100 Machines`);
    act(() => requestReady(0));
    expect(document.querySelector('[data-testid=end-turn-market]')!.textContent!.replace(/\u00a0/g, ' ')).toContain(`only about ${expected} of the 100 Machines`);
    // The warning leads, above what is still pending, and has its own way to the order.
    const check = document.querySelector('.end-turn-confirmation')!;
    const warning = check.querySelector('[data-testid=end-turn-market]')!;
    expect(warning.compareDocumentPosition(check.querySelector('ul')!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(warning.querySelector('.icon')).toBeTruthy();
    click(warning.querySelector('button')!);
    expect(useGame.getState()).toMatchObject({ endTurnConfirmation: null, diplomacyOpen: true, marketDraft: { kind: 'Machines' } });
    act(() => useGame.setState({ diplomacyOpen: false, marketDraft: null }));
    click(button('See the order'));
    expect(useGame.getState()).toMatchObject({ diplomacyOpen: true, diplomacyTab: 'market', marketDraft: { kind: 'Machines' } });
    const { events, lines } = report(before, { 0: orders() });
    expect(events.find((e) => e.type === 'MarketBought')).toMatchObject({ asked: 100, filled: expected, short: 'Treasury' });
    expect(groupLines(lines)[0]!.lines[0]!.buyMore).toBeTruthy();
  });

  it('the notice of a shrunk order is a warning, also when it joins the confirmation that caused it', () => {
    open({ change: (s) => { s.players[0]!.gold = 3_700; } });
    const buy: Order = { type: 'MarketBuy', kind: 'Machines', amount: 100, max_gold: 3_700 };
    act(() => { useGame.getState().editOrders(() => [buy]); root.render(<DecisionNotice />); });
    act(() => { answerDecision('Rome gets 600 Gold.', (os) => [...os, { type: 'GiveGold', to: 1, amount: 600 }]); });
    const notice = host.querySelector('.decision-notice')!;
    expect(notice.classList.contains('bad')).toBe(true);
    expect(text()).toMatch(/Rome gets 600 Gold\. Your order for 100 Machines will now get only about \d+, because less Gold is left\./);
    act(() => { answerDecision('Order cancelled.', () => []); });
    expect(host.querySelector('.decision-notice')!.classList.contains('bad')).toBe(false);
  });

  it('names a rival that bought too only once you have met it', () => {
    const rival: Order[] = [{ type: 'MarketBuy', kind: 'Machines', amount: 60, max_gold: 6_000 }];
    for (const meet of [true, false]) {
      const before = open({ meet });
      pick('Machines');
      type('Machines to buy', '40');
      submit();
      const line = report(before, { 0: orders(), 1: rival }).lines.find((l) => l.weight === 2)!;
      expect(line.text).toContain(meet ? 'Rome bought too, so' : 'other empires bought too, so');
      if (!meet) expect(line.text).not.toContain('Rome');
    }
  });

  it('an order can be changed and cancelled, and one the engine refuses says why', () => {
    open();
    pick('Machines');
    submit();
    click(button('Change'));
    type('Machines to buy', '20');
    submit();
    expect(orders()).toMatchObject([{ type: 'MarketBuy', amount: 20 }]);
    act(() => useGame.setState({ errors: [[{ index: 0, message: 'You have 90 Gold left to spend.' }]] }));
    expect(host.querySelector('[role=alert]')!.textContent).toContain('You have 90 Gold left to spend.');
    click(button('Cancel order'));
    expect(orders()).toEqual([]);
  });

  it.each([['buy', 'sell'], ['sell', 'buy']] as const)('with an order to %s placed, opening it to %s gives that form, and the new order replaces the old one', (first, second) => {
    open();
    const start = (side: 'buy' | 'sell') => act(() => useGame.setState({ marketDraft: { kind: 'Iron', side } }));
    const pressed = () => host.querySelector('.trade-subtab[aria-pressed=true]')?.textContent?.toLowerCase();
    const old: Order = first === 'buy' ? { type: 'MarketBuy', kind: 'Iron', amount: 40, max_gold: 900 } : { type: 'MarketSell', kind: 'Iron', amount: 40 };
    act(() => useGame.setState({ orders: [[old]] }));
    start(first);
    // The same side shows the order, and Change keeps its side.
    expect(host.querySelector('[data-testid=market-ordered]')).not.toBeNull();
    click(button('Change'));
    expect(pressed()).toBe(first);
    expect(host.querySelector('[data-testid=market-replaces]')).toBeNull();
    start(second);
    expect(pressed()).toBe(second);
    expect(host.querySelector('[data-testid=market-replaces]')!.textContent!.replace(/\u00a0/g, ' ')).toBe(`This replaces your order to ${first} 40 Iron.`);
    click(button('Keep the old order'));
    expect(orders()).toEqual([old]);
    act(() => useGame.setState({ marketDraft: null }));
    start(second);
    submit();
    expect(orders()).toMatchObject([{ type: second === 'buy' ? 'MarketBuy' : 'MarketSell', kind: 'Iron', amount: 10 }]);
    expect(host.querySelector('[data-testid=market-ordered]')).not.toBeNull();
  });
});

describe('selling', () => {
  it('sells no more than is free, for the Gold it said', () => {
    const before = open();
    pick('Iron');
    click(button('Sell'));
    type('Iron to sell', '500');
    expect(host.querySelector('[role=alert]')!.textContent).toMatch(/You have 160 Iron free to sell/);
    expect(button(/^Sell 500 Iron/).disabled).toBe(true);
    type('Iron to sell', '30');
    const gold = /about ([\d,]+) Gold/.exec(forecast())![1];
    submit();
    // The list takes the sale off what is free; the form, whose order would replace it, does not.
    expect(host.querySelector('[data-testid=market-row-Iron] td')!.textContent).toBe('130');
    click(button('Change'));
    expect(button('All 160 free')).toBeDefined();
    click(button('Keep the old order'));
    expect(report(before, { 0: orders() }).lines.map((l) => l.text)).toContain(`You sold 30 Iron for ${gold} Gold`);
  });

  it('the Gold breakdown counts what the rule sells, as the turn then pays it', () => {
    const before = open(), income = before.economy.gold_per_turn;
    const rule: Order = { type: 'SetSellAbove', kind: 'Iron', above: 100 };
    expect(goldLedger(before, [], [])).toEqual({ ...income, sales: 0 });
    const planned = goldLedger(before, [rule], []);
    expect(planned.sales).toBeGreaterThan(0);
    expect(planned.total).toBe(income.total + planned.sales);
    expect(planned.parts.at(-1)).toEqual(['Iron sales', planned.sales]);
    const { after } = report(before, { 0: [rule] });
    expect(after.economy.gold - before.economy.gold).toBe(planned.total);
    // In force: it counts with no order, and stops with the order that ends it, a purchase or a refused rule.
    const steady = goldLedger(after, [], []);
    expect(steady.sales).toBe(after.market!.find((m) => m.kind === 'Iron')!.standing!.gold);
    expect(steady.sales).toBeGreaterThan(0);
    expect(goldLedger(after, [{ ...rule, above: null }], []).sales).toBe(0);
    expect(goldLedger(after, [{ type: 'MarketBuy', kind: 'Iron', amount: 5, max_gold: 100 }], []).sales).toBe(0);
    expect(goldLedger(before, [rule], [{ index: 0, message: 'No.' }]).sales).toBe(0);
    // A sale by hand comes first and is not income a turn.
    const byHand = goldLedger(before, [{ type: 'MarketSell', kind: 'Iron', amount: 50 }, rule], []);
    expect(byHand.sales).toBeGreaterThan(0);
    expect(byHand.sales).toBeLessThan(planned.sales);
  });

  it('the standing rule says what it sells this turn, does it, and pauses while you buy', () => {
    const before = open();
    pick('Iron');
    type('Sell all Iron above', '100');
    click(host.querySelector('[data-testid=market-standing] input[type=checkbox]')!);
    expect(orders()).toEqual([{ type: 'SetSellAbove', kind: 'Iron', above: 100 }]);
    const says = host.querySelector('[data-testid=market-standing-forecast]')!.textContent!.replace(/\u00a0/g, ' ');
    const [, sold, gold] = /This turn: (\d+) Iron for about (\d+) Gold/.exec(says)!;
    expect(text()).not.toContain('Your buildings');
    type('Sell all Iron above', '5');
    expect(text()).toContain('Your buildings only use Iron above 10. If you sell down to 5, they may have none to use.');
    type('Sell all Iron above', '100');
    submit();
    expect(host.querySelector('[data-testid=market-standing-forecast]')!.textContent).toContain('Paused this turn');
    const { after, lines } = report(before, { 0: orders().filter((o) => o.type === 'SetSellAbove') });
    expect(lines.map((l) => l.text).join('\n')).toMatch(new RegExp(`Your every-turn sale sold ${sold}( of \\d+)? Iron for ${gold} Gold`));
    // Turning it off again is an order; turning it back on is none.
    act(() => useGame.setState({ views: [after], orders: [[]], errors: [[]] }));
    const box = () => host.querySelector('[data-testid=market-standing] input[type=checkbox]')!;
    click(box());
    expect(orders()).toEqual([{ type: 'SetSellAbove', kind: 'Iron', above: null }]);
    click(box());
    expect(orders()).toEqual([]);
  });

  it('gives way to a build that wants the same stock: the build goes ahead and the engine refuses the sale', () => {
    const view = open({ change: (s) => { s.players[0]!.stock = { Iron: 10 }; s.cities[0]!.buildings = ['Workshop']; } });
    const city = view.cities.find((c) => c.owner === 0)!, option = city.detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Forge')!;
    const list: Order[] = [{ type: 'MarketSell', kind: 'Iron', amount: 10 }, { type: 'SetProduction', city: city.id, item: option.item }];
    expect(client.validate(0, list).map((e) => e.index)).toEqual([0]);
    expect(pendingSpend(view, list).stock.find((s) => s.kind === 'Iron')).toMatchObject({ held: 10, set_aside: 10 });
  });

  const factory = (s: MState) => { s.cities[0]!.buildings = ['Workshop', 'Forge', 'Factory']; };
  const iron = (amount: number) => ({ change: (s: MState) => { s.players[0]!.stock = { Iron: amount }; } });
  const steel = (amount: number) => ({ change: (s: MState) => { factory(s); s.players[0]!.stock = { Iron: 40, Steel: amount, Oil: 40 }; } });
  // The stock at the start, the orders, and the Iron and Steel the forecast gives a turn.
  it.each<[string, Parameters<typeof marketState>[0], Order[], [number, number]]>([
    ['nothing ordered', iron(10), [], [3, 1]],
    ['a sale that empties the stock', iron(10), [{ type: 'MarketSell', kind: 'Iron', amount: 10 }], [4, 0]],
    ['a sale that leaves enough', iron(40), [{ type: 'MarketSell', kind: 'Iron', amount: 10 }], [3, 1]],
    ['a rule that empties the stock', iron(10), [{ type: 'SetSellAbove', kind: 'Iron', above: 0 }], [4, 0]],
    ['a sale by hand beside a rule', iron(20), [{ type: 'MarketSell', kind: 'Iron', amount: 5 }, { type: 'SetSellAbove', kind: 'Iron', above: 2 }], [4, 0]],
    ['a purchase, which arrives after the works run', iron(0), [{ type: 'MarketBuy', kind: 'Iron', amount: 20, max_gold: 2_000 }], [4, 0]],
    ['a purchase that pauses the rule', iron(10), [{ type: 'SetSellAbove', kind: 'Iron', above: 0 }, { type: 'MarketBuy', kind: 'Iron', amount: 5, max_gold: 2_000 }], [3, 1]],
    ['an offer that promises the stock', iron(10), [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 10 }] }], [4, 0]],
    ['a sale of Steel a Factory needs', steel(14), [{ type: 'MarketSell', kind: 'Steel', amount: 14 }], [3, 1]],
    ['a build that sets the Steel aside', steel(14), [{ type: 'SetProduction', city: 0, item: { kind: 'Unit', unit: 'Knight' } }], [3, 1]],
  ])('the forecast of each material is what the turn then does: %s', (_, options, queued, expected) => {
    const before = open(options);
    expect(client.validate(0, queued)).toEqual([]);
    const forecast = pendingSpend(before, queued).stock;
    const income = (kind: string) => forecast.find((s) => s.kind === kind)!.income;
    expect([income('Iron').total, income('Steel').total]).toEqual(expected);
    const { after, events } = report(before, { 0: queued });
    // A chip's tip names every sale that lowers its forecast: the one by hand, and what the rule will sell.
    for (const chip of stockpileChips(before, queued)) {
      const tip = document.createElement('div');
      tip.innerHTML = renderToStaticMarkup(chip.tip);
      const ruleSells = Number(/about (\d+)/.exec(tip.querySelector('[data-testid=stockpile-rule-sale]')?.textContent ?? '')?.[1] ?? 0);
      const sold = events.reduce((n, e) => n + (e.type === 'MarketSold' && e.player === 0 && e.kind === chip.kind ? e.filled : 0), 0);
      expect(sellingNow(queued, [], chip.kind) + ruleSells, chip.kind).toBe(sold);
    }
    for (const s of forecast) {
      const traded = events.reduce((n, e) => ((e.type !== 'MarketSold' && e.type !== 'MarketBought') || e.player !== 0 || e.kind !== s.kind ? n
        : e.type === 'MarketSold' ? n - e.filled : n + e.filled), 0);
      expect(after.stockpiles!.find((x) => x.kind === s.kind)!.held - s.held - traded, s.kind).toBe(s.income.total);
      expect(s.income.parts.reduce((n, [, v]) => n + v, 0), s.kind).toBe(s.income.total);
    }
  });

  it('a refused sale changes no forecast', () => {
    const before = open(iron(10)), sale: Order = { type: 'MarketSell', kind: 'Iron', amount: 10 };
    expect(pendingSpend(before, [sale], [{ index: 0, message: 'No.' }]).stock).toEqual(before.stockpiles);
  });

  it('queued orders leave less to sell', () => {
    const view = open();
    const row = view.market!.find((m) => m.kind === 'Iron')!;
    expect(sellable(view, [], [], row)).toBe(row.can_sell);
    const offer: Order = { type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 25 }] };
    expect(sellable(view, [offer], [], row)).toBe(row.can_sell - 25);
    // A refused offer promises nothing.
    const refused = [{ index: 0, message: 'No.' }], rule: Order = { type: 'SetSellAbove', kind: 'Iron', above: 100 };
    expect(sellable(view, [offer], refused, row)).toBe(row.can_sell);
    expect(goldLedger(view, [offer, rule], []).sales).toBeLessThan(goldLedger(view, [rule], []).sales);
    expect(goldLedger(view, [offer, rule], refused).sales).toBe(goldLedger(view, [rule], []).sales);
  });

  it('a unit’s upkeep forecast leaves out a sale that may not repeat', () => {
    const view = open({ change: (s) => { for (const c of [3, 4, 6, 7, 8]) spawnUnit(s, 0, 'Spearman', fromOffset(c, 8), false); } });
    const rule: Order = { type: 'SetSellAbove', kind: 'Iron', above: 50 };
    expect(view.economy.gold_per_turn.total).toBeLessThan(0);
    expect(goldLedger(view, [rule], []).total).toBeGreaterThan(0);
    act(() => useGame.setState({ orders: [[rule]] }));
    act(() => root.render(<CityPanel city={view.cities.find((c) => c.owner === 0)!} view={view} />));
    const after = [...host.querySelectorAll('[title="Your total Gold/turn once this unit exists"]')].map((e) => e.textContent!.replace(/\u00a0/g, ' '));
    expect(after.length).toBeGreaterThan(0);
    for (const t of after) expect(t).toMatch(/→ −\d+ Gold\/turn before market sales/);
  });
});

it('counts a market order against other purchases, and the materials other orders can use', () => {
  const view = open();
  const buy: Order = { type: 'MarketBuy', kind: 'Machines', amount: 10, max_gold: 900 };
  // Gifts and deals are paid before the market, so only another purchase counts this one's limit as spent.
  expect(freeGold(view, [buy])).toBe(view.economy.gold);
  expect(goldFor(view, [buy], 'Iron')).toBe(view.economy.gold - 900);
  expect(goldFor(view, [buy], 'Machines')).toBe(view.economy.gold);
  expect(freeExportableResource(view, [{ type: 'MarketSell', kind: 'Steel', amount: 15 }], 'Steel')).toBe(25);
});

it('an offer shows the market’s price for the same amount', () => {
  const view = open();
  const price = marketPrice(view, 'Machines', 30)!;
  expect(price.buy).toBeGreaterThan(price.sell);
  expect(mutuallyRevealedResources(view, 1)).toContain('Machines');
  expect(marketPrice({ ...view, market: undefined }, 'Machines', 30)).toBeNull();
});

it('a material you lack the technology for says which one, and can’t be chosen', () => {
  open({ techs: ['BronzeWorking', 'IronWorking'] });
  const row = host.querySelector('[data-testid=market-row-Machines]')!;
  expect(row.textContent).toMatch(/You need .+ to trade Machines\./);
  expect(row.querySelector('button')).toBeNull();
});

it('the Inca use no Gold: Diplomacy opens on Empires, never on the market', () => {
  open({ faction: 'Inca' });
  act(() => { useGame.setState({ diplomacyOpen: true, diplomacyTab: 'market' }); root.render(<DiplomacyPanel />); });
  const tabs = [...document.querySelectorAll('[role=tab]')];
  expect(tabs.map((t) => t.textContent)).not.toContain('World market');
  expect(tabs.find((t) => t.getAttribute('aria-selected') === 'true')!.textContent).toBe('Empires');
  expect(document.querySelector('[data-testid=world-market]')).toBeNull();
});

it('a report of an order that got nothing offers to try again, not to buy "more"', () => {
  const view = open();
  const bought = (filled: number) => formatEvents([{ type: 'MarketBought', player: 0, kind: 'Iron', asked: 10, filled, gold: filled * 5, max_gold: 60, short: 'Limit' }], contextFromViews(view, view))[0]!.buyMore;
  expect(bought(0)).toEqual({ kind: 'Iron', amount: 10, none: true });
  expect(bought(4)).toEqual({ kind: 'Iron', amount: 6 });
});

it('names your short market orders in This Turn, and nobody else’s', () => {
  const view = open(), ctx = contextFromViews(view, view);
  const urgent = (e: object) => formatEvents([{ kind: 'Iron', asked: 10, gold: 20, ...e } as never], ctx)[0]!.urgent;
  const buy = { type: 'MarketBought', max_gold: 60, short: 'Limit' }, sell = { type: 'MarketSold', short: 'Stock' };
  expect(urgent({ ...buy, player: 0, filled: 4 })).toEqual({ kind: 'failed', label: 'Bought 4 of 10 Iron' });
  expect(urgent({ ...buy, player: 0, filled: 0 })).toEqual({ kind: 'failed', label: 'No Iron bought' });
  expect(urgent({ ...sell, player: 0, filled: 4 })).toEqual({ kind: 'failed', label: 'Sold 4 of 10 Iron' });
  expect(urgent({ ...buy, player: 1, filled: 4 })).toBeUndefined();
  expect(urgent({ ...buy, player: 0, filled: 10, short: undefined })).toBeUndefined();
});

it('says how to get more of a material: the market, a deal, or a trade for the Inca', () => {
  expect(howToGet(open(), 'Iron')).toBe('buy Iron at the world market');
  expect(howToGet(open({ techs: ['BronzeWorking', 'IronWorking'] }), 'Machines', 'it')).toBe('buy it in a deal');
  expect(howToGet(open({ faction: 'Inca' }), 'Iron')).toBe('trade for Iron in a deal');
});

it('prices keep the digits that matter', () => {
  expect([64, 1_920, 9_999, 124_000].map(priceText)).toEqual(['0.64', '19.2', '100', '1,240']);
});
