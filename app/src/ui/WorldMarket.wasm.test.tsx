// @vitest-environment happy-dom
// The world market tab against the real engine: the price it shows is what the turn then charges and pays.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { formatEvents, contextFromViews } from '../format';
import { freeExportableResource, freeGold, mutuallyRevealedResources } from '../deals';
import { goldFor, goldLedger, howToGet, marketPrice, MOST_A_TURN, purchaseCost, rulePurchases, sellable, sellingNow } from '../market';
import { useGame } from '../store';
import { fromOffset } from '../hex';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient, spawnUnit } from '../test/fixtureEngine';
import type { MState } from '../test/fixtureState';
import { marketState } from '../test/marketState';
import { freeStock } from '../stockpile';
import { sameItem } from '../data';
import type { BuildingKind, Order, PlayerView, ProductionItem, StockpileView, UnitKind } from '../types';
import { CityPanel } from './CityPanel';
import { DiplomacyPanel } from './DiplomacyPanel';
import { pendingSpend } from './productionPurchases';
import { stockpileChips } from './SupplyChips';
import { WorldMarket } from './WorldMarket';

const FACTORY: ProductionItem = { kind: 'Building', building: 'Factory' };
const KNIGHT: ProductionItem = { kind: 'Unit', unit: 'Knight' };
const MUNITIONS_WORKS: ProductionItem = { kind: 'Building', building: 'MunitionsWorks' };
const PLANT: ProductionItem = { kind: 'Building', building: 'HaberBoschPlant' };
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
const report = (before: PlayerView, turn: Record<number, Order[]>) => {
  const { events } = client.endTurn(turn);
  const after = client.view(0);
  return { after, events, lines: formatEvents(events, contextFromViews(before, after)).filter((l) => /Machines|Iron/.test(l.text)) };
};

it.each([['MarketBuy', 'Can’t buy 10'], ['MarketSell', 'Can’t sell 10']] as const)('a refused %s is said to fail, and the standing sale runs', (kind, words) => {
  open();
  pick('Iron');
  const rule: Order = { type: 'SetSellAbove', kind: 'Iron', above: 100 };
  const forecast = () => host.querySelector('[data-testid=market-standing-forecast]')!.textContent!;
  act(() => useGame.setState({ orders: [[rule]] }));
  const alone = forecast();
  expect(alone).toMatch(/^This turn: /);
  act(() => useGame.setState({ orders: [[{ type: kind, kind: 'Iron', amount: 10 }, rule]], errors: [[{ index: 0, message: 'Not now.' }]] }));
  expect(host.querySelector('[data-testid=market-row-Iron] small')!.textContent).toBe(words);
  expect(text()).toContain(`${words} Iron`);
  expect(text()).not.toMatch(/Buying|Selling 10|Paused this turn/);
  expect(forecast()).toBe(alone);
  // Change and Cancel still act on the refused order.
  click(button('Change'));
  expect(host.querySelector<HTMLInputElement>(`input[aria-label="Iron to ${kind === 'MarketBuy' ? 'buy' : 'sell'}"]`)!.value).toBe('10');
  // Reopened, the market shows the order again.
  act(() => root.render(null));
  act(() => root.render(<Screen />));
  pick('Iron');
  const cancel = button(/^Cancel order$/);
  expect(cancel).toBeTruthy();
  click(cancel!);
  expect(orders()).toEqual([rule]);
});

describe('buying', () => {
  it('the table shows three figures a material, and the ticket names next turn’s price', () => {
    const before = open(), row = before.market!.find((m) => m.kind === 'Machines')!;
    const cells = () => [...host.querySelectorAll('[data-testid=market-row-Machines] td')].map((td) => td.textContent!);
    pick('Machines');
    type('Machines to buy', '10');
    expect(cells()).toEqual(['4', '0', String(Math.round(row.buy_price / 10) / 10)]);
    const next = /next turn Machines costs ([\d.]+) Gold/.exec(text())![1];
    submit();
    const { after } = report(before, { 0: orders() });
    act(() => useGame.setState({ views: [after], orders: [[]], errors: [[]] }));
    expect(cells()[2]).toBe(`▲${next}`);
    expect(host.querySelector('.market-moved')!.getAttribute('aria-label')).toBe('Rose last turn');
  });

  it('says the cost on the button, and the turn charges exactly that', () => {
    const before = open();
    pick('Machines');
    type('Machines to buy', '40');
    const cost = purchaseCost(before, 'Machines', 40)!;
    const name = `Buy 40 Machines for ${cost.toLocaleString('en-US')} Gold`;
    expect(button(name)).toBeTruthy();
    expect(text()).toContain('Arrives next turn, even if no empire sells any.');
    expect(host.querySelectorAll('.btn.primary')).toHaveLength(1);
    submit();
    expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Machines', amount: 40 }]);
    expect(useGame.getState().errors[0]).toEqual([]);
    expect(text()).toContain(`Buying 40 Machines for ${cost.toLocaleString('en-US')} Gold`);
    const { after, events, lines } = report(before, { 0: orders() });
    expect(events.find((e) => e.type === 'MarketBought')).toMatchObject({ amount: 40, gold: cost });
    expect(lines.map((l) => l.text)).toContain(`You bought 40 Machines for ${cost} Gold`);
    expect(after.stockpiles!.find((s) => s.kind === 'Machines')!.held).toBe(44);
  });

  it('fills the whole order at the price shown, whatever a rival buys the same turn', () => {
    const before = open(), cost = purchaseCost(before, 'Machines', 40);
    const buy: Order[] = [{ type: 'MarketBuy', kind: 'Machines', amount: 40 }];
    const { events, after } = report(before, { 0: buy, 1: [{ type: 'MarketBuy', kind: 'Machines', amount: 50 }] });
    expect(events.find((e) => e.type === 'MarketBought' && e.player === 0)).toMatchObject({ amount: 40, gold: cost });
    const price = (v: PlayerView) => v.market!.find((m) => m.kind === 'Machines')!.buy_price;
    expect(price(after)).toBeGreaterThan(price(before));
  });

  it('says why an amount can’t be bought: past the most a turn, or more Gold than is free', () => {
    open({ change: (s) => { s.players[0]!.gold = 500; } });
    pick('Machines');
    type('Machines to buy', String(MOST_A_TURN + 1));
    expect(host.querySelector('[role=alert]')!.textContent).toContain(`You can buy 1 to ${MOST_A_TURN} Machines a turn.`);
    submit();
    type('Machines to buy', '50');
    expect(host.querySelector('[role=alert]')!.textContent!.replace(/\u00a0/g, ' ')).toMatch(/50 Machines costs [\d,]+ Gold\. You have 500 free\./);
    expect(host.querySelector<HTMLButtonElement>('button[type=submit]')!.disabled).toBe(true);
    submit();
    expect(orders()).toEqual([]);
    // The engine refuses it too.
    expect(client.validate(0, [{ type: 'MarketBuy', kind: 'Machines', amount: 50 }])).toHaveLength(1);
  });

  it('buying and selling the same goods again loses Gold', () => {
    const view = open();
    for (const amount of [1, 10, 50]) {
      const price = marketPrice(view, 'Iron', amount)!;
      expect(price.sell).toBeLessThan(price.buy!);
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
    const pressed = () => host.querySelector('.market-form .trade-subtab[aria-pressed=true]')?.textContent?.toLowerCase();
    const old: Order = first === 'buy' ? { type: 'MarketBuy', kind: 'Iron', amount: 40 } : { type: 'MarketSell', kind: 'Iron', amount: 40 };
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

describe('keeping a stock', () => {
  const rule: Order = { type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 100, price: 9 } };
  const coal = (v: PlayerView) => v.stockpiles!.find((s) => s.kind === 'Coal')!;
  const says = () => host.querySelector('[data-testid=market-keep-forecast]')!.textContent!.replace(/\u00a0/g, ' ');
  const box = () => host.querySelector('[data-testid=market-keep] input[type=checkbox]')!;
  const show = (view: PlayerView, list: Order[] = []) => act(() => useGame.setState({ views: [view], orders: [list], errors: [[]] }));

  it('the rule says what it buys this turn, buys it, and goes on until there is enough', () => {
    const before = open({ change: (s) => { s.players[0]!.stock = { Coal: 30 }; } });
    pick('Coal');
    expect(host.querySelectorAll('[data-testid=market-standing] input:not([type=checkbox])')).toHaveLength(0);
    click(box());
    type('Keep at least this much Coal', '100');
    type('Most Gold for one Coal', '9');
    expect(orders()).toEqual([rule]);
    const [, n, gold] = /This turn: (\d+) Coal for (\d+) Gold/.exec(says())!;
    expect(goldLedger(before, orders(), [])).toMatchObject({ purchases: Number(gold), total: before.economy.gold_per_turn.total - Number(gold) });
    const first = report(before, { 0: orders() });
    expect(formatEvents(first.events, contextFromViews(before, first.after)).map((l) => l.text)).toContain(`Your every-turn purchase bought ${n} Coal for ${gold} Gold`);
    expect(coal(first.after).held).toBe(30 + Number(n));
    expect(first.after.economy.gold - before.economy.gold).toBe(before.economy.gold_per_turn.total - Number(gold));
    show(first.after);
    expect(says()).toMatch(/This turn: 20 Coal/);
    const { after } = report(first.after, {});
    show(after);
    expect(says()).toBe('You have enough.');
    // Turning it off is an order; turning it back on is none.
    click(box());
    expect(orders()).toEqual([{ type: 'SetStandingBuy', kind: 'Coal', rule: null }]);
    click(box());
    expect(orders()).toEqual([]);
  });

  // Offers and upkeep come first, whatever the orders do to this turn's income.
  it('buys exactly what it says, with little Gold and orders that use it', () => {
    const SPEARMAN: ProductionItem = { kind: 'Unit', unit: 'Spearman' }, WALLS: ProductionItem = { kind: 'Building', building: 'Walls' };
    let seed = 7, waited = 0, bought = 0, offered = 0, income = 0;
    const pick = (n: number) => { seed = (seed * 48271) % 2147483647; return seed % n; };
    for (let game = 0; game < 300; game++) {
      const army = pick(14), swiss = pick(3) === 0;
      const before = open({ faction: swiss ? 'Switzerland' : 'Germany', change: (s) => {
        const p = s.players[0]!, c = s.cities[0]!;
        p.gold = pick(swiss ? 320 : 90);
        p.stock = { Iron: pick(3), Coal: pick(3) };
        s.players[1]!.stock = { Iron: 50 };
        for (let i = 0; i < army; i++) spawnUnit(s, 0, 'Spearman', fromOffset(1 + i, 12), false);
        if (pick(2)) { c.producing = pick(2) ? SPEARMAN : WALLS; c.prod = pick(2) ? 9999 : pick(60); c.productionQueue = pick(2) ? [SPEARMAN, SPEARMAN] : []; }
        else if (pick(2)) c.productionQueue = [SPEARMAN];
      } });
      const soldiers = before.units.filter((u) => u.owner === 0 && u.kind === 'Spearman');
      const queued = ([
        pick(2) && { type: 'SetStandingBuy', kind: 'Iron', rule: { keep: 1 + pick(20), price: 9 } },
        { type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 1 + pick(20), price: 9 } },
        pick(3) === 0 && { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 1 + pick(Math.max(1, before.economy.gold)), ...(pick(2) && { gold_per_turn: 1 + pick(5) }), resources: [{ resource: 'Iron', amount: -5 }] },
        pick(3) === 0 && soldiers.length && { type: 'DisbandUnit', unit: soldiers[0]!.id },
        pick(3) === 0 && { type: 'BuyItem', city: 0, item: SPEARMAN },
        pick(4) === 0 && { type: 'SetProduction', city: 0, item: WALLS },
        pick(4) === 0 && { type: 'SetProductionQueue', city: 0, queue: [WALLS, SPEARMAN] },
        pick(4) === 0 && { type: 'SetProduction', city: 0, item: { kind: 'Project', project: 'Gold' } },
        pick(3) === 0 && { type: 'SetScienceConversion', to: pick(2) ? 'Food' : 'Gold' },
        pick(4) === 0 && { type: 'MarketBuy', kind: 'Steel', amount: 1 + pick(5) },
      ].filter(Boolean) as Order[]).filter((o) => !client.validate(0, [o]).length);
      if (client.validate(0, queued).length) continue;
      const said = [...rulePurchases(before, queued, [])].flatMap(([kind, p]) => (p.bought ? [[kind, p.bought, p.gold]] : []));
      const { events } = report(before, { 0: queued });
      const did = events.flatMap((e) => (e.type === 'MarketBought' && e.player === 0 && e.standing ? [[e.kind, e.amount, e.gold]] : []));
      expect(did, `${game}: ${before.economy.gold} Gold, ${before.economy.gold_per_turn.total} a turn, ${JSON.stringify(queued)}`).toEqual(said);
      if (did.length) bought++; else waited++;
      if (queued.some((o) => o.type === 'ProposeTreaty')) offered++;
      if (queued.some((o) => o.type === 'SetScienceConversion' || (o.type === 'SetProduction' && o.item?.kind === 'Project'))) income++;
    }
    expect(bought).toBeGreaterThan(20);
    expect(waited).toBeGreaterThan(15);
    expect(offered).toBeGreaterThan(5);
    expect(income, 'orders that change the income').toBeGreaterThan(20);
  }, 120_000);

  it('says why it waits: the price, no Gold, or an order by hand', () => {
    const view = open({ change: (s) => { s.players[0]!.stock = {}; } });
    pick('Coal');
    show(view, [{ type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 50, price: 2 } }]);
    expect(says()).toBe('Waiting: 1 Coal costs 7 Gold, above your limit.');
    // The list rounds the price to 5.0, and one unit still costs 6.
    const near = open({ change: (s) => { s.players[0]!.stock = {}; s.players[0]!.gold = 6200; s.rest = { ...s.rest, market: { Iron: 43 } }; } });
    pick('Iron');
    show(near, [{ type: 'SetStandingBuy', kind: 'Iron', rule: { keep: 50, price: 5 } }]);
    expect(says()).toBe('Waiting: 1 Iron costs 6 Gold, above your limit.');
    pick('Coal');
    show(view, [rule, { type: 'MarketBuy', kind: 'Coal', amount: 5 }]);
    expect(says()).toBe('Paused this turn, because you are trading Coal by hand.');
    const poor = open({ change: (s) => { s.players[0]!.gold = 0; } });
    show(poor, [rule]);
    pick('Coal');
    expect(says()).toBe('Waiting: you need 2 Gold for upkeep and payments.');
    show(view, [rule, { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: view.economy.gold }]);
    expect(says()).toBe('Waiting: you have no Gold to spare.');
    // Interest may be what pays for the offer, and a purchase can lower it.
    const swiss = open({ faction: 'Switzerland', change: (s) => { s.players[0]!.gold = 400; } });
    show(swiss, [rule, { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold_per_turn: 3 }]);
    pick('Coal');
    expect(says()).toBe('Paused to protect your interest while you offer Gold each turn.');
  });

  it('with both rules, sells only above what it keeps', () => {
    const before = open({ change: (s) => { s.players[0]!.stock = { Coal: 90 }; } });
    const both: Order[] = [{ ...rule, rule: { keep: 60, price: 9 } } as Order, { type: 'SetSellAbove', kind: 'Coal', above: 10 }];
    pick('Coal');
    show(before, both);
    expect(host.querySelector('[data-testid=market-standing-forecast]')!.textContent).toContain('30');
    const { after } = report(before, { 0: both });
    expect(coal(after).held).toBe(60);
    show(after);
    expect(host.querySelector('[data-testid=market-standing-forecast]')!.textContent).toBe('Sells only above 60, the amount you keep.');
  });
});

it('Trade and News agree when Iron moves within the displayed tenth', () => {
  open();
  for (const [type, amount, direction] of [['MarketBuy', 3, 'Rose'], ['MarketSell', 2, 'Fell']] as const) {
    client.endTurn({ 0: [{ type, kind: 'Iron', amount }] });
    act(() => useGame.setState({ views: [client.view(0)] }));
    expect(host.querySelector('[data-testid=market-row-Iron] .market-moved')?.getAttribute('aria-label')).toBe(`${direction} last turn`);
    click(button('News'));
    expect(host.querySelector('.market-news strong')?.textContent).toBe(`Iron ${direction.toLowerCase()} slightly, to 4.6 Gold.`);
    click(button('Trade'));
  }
});

it('equal purchases and sales leave Iron unchanged in Trade and News', () => {
  open();
  client.endTurn({ 0: [{ type: 'MarketBuy', kind: 'Iron', amount: 10 }], 1: [{ type: 'MarketSell', kind: 'Iron', amount: 10 }] });
  act(() => useGame.setState({ views: [client.view(0)] }));
  expect(host.querySelector('[data-testid=market-row-Iron] .market-moved')).toBeNull();
  click(button('News'));
  expect(host.querySelector('.market-news strong')?.textContent).toBe('Iron still costs 4.6 Gold.');
});

it('the news says who traded what, and what it did to the price', () => {
  const before = open({ change: (s) => { s.players[0]!.stock = { Iron: 20 }; } });
  click(button('News'));
  expect(text()).toContain('Nobody has traded at the world market lately.');
  const { after } = report(before, { 0: [{ type: 'MarketSell', kind: 'Iron', amount: 20 }], 1: [{ type: 'MarketBuy', kind: 'Iron', amount: 50 }, { type: 'MarketBuy', kind: 'Oil', amount: 10 }] });
  act(() => useGame.setState({ views: [after], orders: [[]], errors: [[]] }));
  const news = host.querySelector('[data-testid=market-news]')!;
  expect(news.querySelector('h3')!.textContent).toBe('Last turn');
  const lines = [...news.querySelectorAll('li')].map((li) => li.textContent!);
  expect(lines).toHaveLength(2);
  expect(lines[0]).toMatch(/^Iron rose from 4\.6 to 4\.9 Gold\..* bought 50\. You sold 20\.$/);
});

describe('selling', () => {
  it('sells no more than is free, for the Gold it said', () => {
    const before = open({ change: (s) => { s.players[0]!.stock!.Iron = 40; } });
    pick('Iron');
    click(button('Sell'));
    type('Iron to sell', '50');
    expect(host.querySelector('[role=alert]')!.textContent).toMatch(/You have 40 Iron free to sell/);
    expect(button(/^Sell 50 Iron/).disabled).toBe(true);
    type('Iron to sell', '30');
    const gold = /for ([\d,]+) Gold/.exec(button(/^Sell 30 Iron/).textContent!.replace(/\u00a0/g, ' '))![1];
    submit();
    // The list takes the sale off what is free; the form, whose order would replace it, does not.
    expect(host.querySelector('[data-testid=market-row-Iron] td')!.textContent).toBe('10');
    click(button('Change'));
    expect(button('All 40 free')).toBeDefined();
    click(button('Keep the old order'));
    expect(report(before, { 0: orders() }).lines.map((l) => l.text)).toContain(`You sold 30 Iron for ${gold} Gold`);
  });

  it('the Gold breakdown counts what the rule sells, as the turn then pays it', () => {
    const before = open(), income = before.economy.gold_per_turn;
    const rule: Order = { type: 'SetSellAbove', kind: 'Iron', above: 100 };
    expect(goldLedger(before, [], [])).toEqual({ ...income, sales: 0, purchases: 0 });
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
    expect(goldLedger(after, [{ type: 'MarketBuy', kind: 'Iron', amount: 5 }], []).sales).toBe(0);
    expect(goldLedger(before, [rule], [{ index: 0, message: 'No.' }]).sales).toBe(0);
    // A sale by hand comes first and is not income a turn.
    const byHand = goldLedger(before, [{ type: 'MarketSell', kind: 'Iron', amount: 20 }, rule], []);
    expect(byHand.sales).toBeGreaterThan(0);
    expect(byHand.sales).toBeLessThan(planned.sales);
  });

  it('the standing rule says what it sells this turn, does it, and pauses while you buy', () => {
    const before = open();
    pick('Iron');
    click(host.querySelector('[data-testid=market-sell] input[type=checkbox]')!);
    type('Sell Iron above', '100');
    expect(orders()).toEqual([{ type: 'SetSellAbove', kind: 'Iron', above: 100 }]);
    const says = host.querySelector('[data-testid=market-standing-forecast]')!.textContent!.replace(/\u00a0/g, ' ');
    const [, sold, gold] = /This turn: (\d+) Iron for (\d+) Gold/.exec(says)!;
    submit();
    expect(host.querySelector('[data-testid=market-standing-forecast]')!.textContent).toContain('Paused this turn');
    const { after, lines } = report(before, { 0: orders().filter((o) => o.type === 'SetSellAbove') });
    expect(lines.map((l) => l.text).join('\n')).toMatch(new RegExp(`Your every-turn sale sold ${sold} Iron for ${gold} Gold`));
    // Turning it off again is an order; turning it back on is none.
    act(() => useGame.setState({ views: [after], orders: [[]], errors: [[]] }));
    const box = () => host.querySelector('[data-testid=market-sell] input[type=checkbox]')!;
    click(box());
    expect(orders()).toEqual([{ type: 'SetSellAbove', kind: 'Iron', above: null }]);
    click(box());
    expect(orders()).toEqual([]);
  });

  it('gives way to a build that wants the same stock: the build goes ahead and the engine refuses the sale', () => {
    const view = open({ change: (s) => { s.players[0]!.stock = { Iron: 40, Coal: 20 }; s.cities[0]!.buildings = ['Workshop']; } });
    const city = view.cities.find((c) => c.owner === 0)!, option = city.detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Forge')!;
    const list: Order[] = [{ type: 'MarketSell', kind: 'Iron', amount: 40 }, { type: 'SetProduction', city: city.id, item: option.item }];
    expect(client.validate(0, list).map((e) => e.index)).toEqual([0]);
    expect(pendingSpend(view, list).stock.find((s) => s.kind === 'Iron')).toMatchObject({ held: 40, set_aside: 40 });
  });

  const iron = (amount: number): Parameters<typeof marketState>[0] => ({ change: (s) => { s.players[0]!.stock = { Iron: amount, Coal: 10, Steel: 14 }; } });
  it('the next price counts what the rule sells beside a sale by hand', () => {
    const before = open({ change: (s) => { s.players[0]!.stock = { Iron: 160 }; } });
    pick('Iron');
    act(() => useGame.getState().editOrders((os) => [...os, { type: 'SetSellAbove', kind: 'Iron', above: 50 }]));
    act(() => root.render(<Screen />));
    act(() => button('Sell').click());
    type('Iron to sell', '30');
    const next = Number(/next turn Iron costs ([\d.]+) Gold/.exec(text())![1]);
    submit();
    expect(orders()).toHaveLength(2);
    const { after } = report(before, { 0: orders() });
    expect(Math.round(after.market!.find((m) => m.kind === 'Iron')!.buy_price / 10) / 10).toBe(next);
  });

  // A Forge works on what the orders leave: 2 Iron and 1 Coal make 3 Steel.
  it.each<[string, Parameters<typeof marketState>[0], Order[], number]>([
    ['nothing ordered', iron(10), [], 3],
    ['a sale that empties the stock', iron(10), [{ type: 'MarketSell', kind: 'Iron', amount: 10 }], 0],
    ['a rule that empties the stock', iron(10), [{ type: 'SetSellAbove', kind: 'Iron', above: 0 }], 0],
    ['a purchase', iron(0), [{ type: 'MarketBuy', kind: 'Iron', amount: 20 }], 0],
    ['an offer that promises the stock', iron(10), [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 10 }] }], 3],
    ['a build that sets the Steel aside', iron(10), [{ type: 'SetProduction', city: 0, item: { kind: 'Unit', unit: 'Knight' } }], 3],
    ['a sale that leaves too little Coal', iron(10), [{ type: 'MarketSell', kind: 'Coal', amount: 10 }], 0],
    ['a next build that needs the Iron', iron(41), [{ type: 'SetProductionQueue', city: 0, queue: [{ kind: 'Unit', unit: 'Spearman' }, { kind: 'Building', building: 'MunitionsWorks' }] }], 3],
    ['a next build that needs all of the Iron', iron(20), [{ type: 'SetProductionQueue', city: 0, queue: [{ kind: 'Unit', unit: 'Spearman' }, { kind: 'Building', building: 'MunitionsWorks' }] }], 0],
  ])('the forecast of each material is what the turn then does: %s', (_, options, queued, steel) => {
    const before = open(options);
    expect(client.validate(0, queued)).toEqual([]);
    const forecast = pendingSpend(before, queued).forecast();
    const income = (kind: string) => forecast.find((s) => s.kind === kind)!.income;
    expect([income('Iron').total, income('Coal').total, income('Steel').total]).toEqual(steel ? [-2, -1, 3] : [0, 0, 0]);
    const { after, events } = report(before, { 0: queued });
    // A chip's tip names every sale that lowers its forecast: the one by hand, and what the rule will sell.
    for (const chip of stockpileChips(before, queued)) {
      const tip = document.createElement('div');
      tip.innerHTML = renderToStaticMarkup(chip.tip);
      const ruleSells = Number(/(\d+)$/.exec(tip.querySelector('[data-testid=stockpile-rule-sale]')?.textContent ?? '')?.[1] ?? 0);
      const sold = events.reduce((n, e) => n + (e.type === 'MarketSold' && e.player === 0 && e.kind === chip.kind ? e.amount : 0), 0);
      expect(sellingNow(queued, [], chip.kind) + ruleSells, chip.kind).toBe(sold);
    }
    for (const s of forecast) {
      const traded = events.reduce((n, e) => ((e.type !== 'MarketSold' && e.type !== 'MarketBought') || e.player !== 0 || e.kind !== s.kind ? n
        : e.type === 'MarketSold' ? n - e.amount : n + e.amount), 0);
      expect(after.stockpiles!.find((x) => x.kind === s.kind)!.held - s.held - traded, s.kind).toBe(s.income.total);
      expect(s.income.parts.reduce((n, [, v]) => n + v, 0), s.kind).toBe(s.income.total);
    }
  });

  const factoryCity = (s: MState) => { s.cities[0]!.buildings = ['Workshop', 'Forge', 'Factory']; s.cities[0]!.population = 8; };
  // The engine works the forecast out from this turn's orders (`StockPlan`), so it holds for the turns after too.
  it.each<[string, (s: MState) => void, Order[]]>([
    ['a rule set earlier', (s) => { s.players[0]!.stock = { Iron: 60, Coal: 12 }; s.players[0]!.sell_above = { Iron: 20 }; }, []],
    ['a rule set earlier, then changed', (s) => { s.players[0]!.stock = { Iron: 60, Coal: 12 }; s.players[0]!.sell_above = { Iron: 20 }; }, [{ type: 'SetSellAbove', kind: 'Iron', above: 5 }]],
    ['a purchase that pauses the rule', (s) => { s.players[0]!.stock = { Iron: 60, Coal: 12 }; s.players[0]!.sell_above = { Iron: 20 }; }, [{ type: 'MarketBuy', kind: 'Iron', amount: 5 }]],
    ['a Factory bought this turn', (s) => { s.cities[0]!.population = 8; s.players[0]!.stock = { Steel: 60, Coal: 55 }; }, [{ type: 'BuyItem', city: 0, item: { kind: 'Building', building: 'Factory' } }]],
    ['a purchase while a rule sells', (s) => { s.players[0]!.stock = { Coal: 1 }; s.players[0]!.sell_above = { Iron: 0 }; s.rest = { ...s.rest, market: { Iron: -570 } }; }, [{ type: 'MarketBuy', kind: 'Iron', amount: 10 }]],
    ['a Factory finished this turn', (s) => { s.cities[0]!.population = 8; s.cities[0]!.prod = 439; s.cities[0]!.producing = FACTORY; s.players[0]!.stock = { Steel: 60, Coal: 55 }; }, []],
    ['a Factory finished this turn, with another order queued', (s) => { s.cities[0]!.population = 8; s.cities[0]!.prod = 439; s.cities[0]!.producing = FACTORY; s.players[0]!.stock = { Steel: 60, Coal: 55 }; }, [{ type: 'SetSellAbove', kind: 'Iron', above: 5 }]],
    ['a Knight that starts once the Walls are done', (s) => { s.cities[0]!.population = 8; s.cities[0]!.prod = 9999; s.cities[0]!.producing = { kind: 'Building', building: 'Walls' }; s.cities[0]!.productionQueue = [KNIGHT, MUNITIONS_WORKS]; s.players[0]!.stock = { Iron: 2, Coal: 1, Steel: 10 }; }, [{ type: 'SetSellAbove', kind: 'Iron', above: 50 }]],
    ['a Knight that waits for Steel', (s) => { s.cities[0]!.population = 8; s.cities[0]!.prod = 9999; s.cities[0]!.producing = { kind: 'Building', building: 'Walls' }; s.cities[0]!.productionQueue = [KNIGHT, MUNITIONS_WORKS]; s.players[0]!.stock = { Iron: 2, Coal: 1, Steel: 5 }; }, [{ type: 'SetSellAbove', kind: 'Iron', above: 50 }]],
    ['a Haber–Bosch Plant started', (s) => { factoryCity(s); s.players[0]!.stock = { Iron: 20, Coal: 30, Steel: 5 }; }, [{ type: 'SetProduction', city: 0, item: PLANT }]],
    ['a Haber–Bosch Plant given up', (s) => { factoryCity(s); s.players[0]!.stock = { Iron: 20, Coal: 30, Steel: 5 }; s.cities[0]!.producing = PLANT; }, [{ type: 'SetProduction', city: 0, item: { kind: 'Unit', unit: 'Spearman' } }]],
  ])('the outlook holds for the next turns: %s', (name, change, queued) => {
    let view = open({ change });
    expect(client.validate(0, queued)).toEqual([]);
    const forecast = pendingSpend(view, queued).forecast();
    if (name.includes('finished')) expect(forecast.find((s) => s.kind === 'Machines')!.coming[0]).toBe(3);
    const kinds = ['Iron', 'Coal', 'Steel', 'Machines', 'Niter'] as const;
    const free = (rows: StockpileView[], kind: string) => freeStock(rows.find((s) => s.kind === kind)!);
    for (let turn = 1; turn <= 4; turn++) {
      client.endTurn(turn === 1 ? { 0: queued } : {});
      view = client.view(0);
      expect(kinds.map((k) => free(view.stockpiles!, k)), `turn ${turn}`)
        .toEqual(kinds.map((k) => free(forecast, k) + forecast.find((s) => s.kind === k)!.coming[turn - 1]!));
    }
  });

  // The engine answers for cities no order touches (its own test tries every queue). Here the orders change the plan.
  it('the forecast after any change of plan is what the turn then does', () => {
    const building = (b: BuildingKind): ProductionItem => ({ kind: 'Building', building: b }), unit = (u: UnitKind): ProductionItem => ({ kind: 'Unit', unit: u });
    const items = [building('Walls'), building('Workshop'), building('Forge'), FACTORY, MUNITIONS_WORKS, building('ChipFab'), PLANT, KNIGHT, unit('Musketman'), unit('Spearman')];
    const kinds = ['Iron', 'Coal', 'Niter', 'Silicon', 'Steel', 'Munitions', 'Machines'] as const;
    let seed = 1, tried = 0, moved = 0;
    const pick = (n: number) => { seed = (seed * 48271) % 2147483647; return seed % n; };
    for (let game = 0; game < 150; game++) {
      const view = open({ change: (s) => {
        const c = s.cities[0]!;
        c.population = 3 + pick(8);
        c.buildings = (['Workshop', 'Forge', 'Factory'] as BuildingKind[]).slice(0, pick(4));
        c.prod = [0, 60, 199, 9999][pick(4)]!;
        c.lastAttackedTurn = pick(4) ? undefined : s.turn - 1;
        s.players[0]!.stock = Object.fromEntries(kinds.map((k) => [k, [0, 1, 2, 4, 10, 20, 45, 90][pick(8)]!]));
      } });
      let queue: ProductionItem[] = [];
      for (let i = pick(6); i >= 0; i--) {
        const longer = [...queue, items[pick(items.length)]!];
        if (!client.validate(0, [{ type: 'SetProductionQueue', city: 0, queue: longer }]).length) queue = longer;
      }
      if (!queue.length) continue;
      const queued: Order[] = [{ type: 'SetProductionQueue', city: 0, queue }];
      const spend = pendingSpend(view, queued), before = spend.stock, forecast = spend.forecast();
      const free = (rows: readonly StockpileView[], k: string) => freeStock(rows.find((s) => s.kind === k)!);
      client.endTurn({ 0: queued });
      const after = client.view(0).stockpiles!;
      expect(kinds.map((k) => free(before, k) + forecast.find((s) => s.kind === k)!.coming[0]!), `${game}: ${JSON.stringify(queue)} ${JSON.stringify(view.cities[0]!.detail!.buildings)} ${kinds.map((k) => free(view.stockpiles!, k))}`).toEqual(kinds.map((k) => free(after, k)));
      tried++;
      if (!sameItem(client.view(0).cities[0]!.detail!.producing ?? null, queue[0]!)) moved++;
    }
    expect(tried).toBeGreaterThan(100);
    expect(moved).toBeGreaterThan(15);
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
    for (const t of after) expect(t).toMatch(/→ −\d+ Gold\/turn before market trades/);
  });
});

it('counts a market order against other purchases, and the materials other orders can use', () => {
  const view = open();
  const buy: Order = { type: 'MarketBuy', kind: 'Machines', amount: 10 }, cost = purchaseCost(view, 'Machines', 10)!;
  expect(freeGold(view, [buy])).toBe(view.economy.gold - cost);
  expect(goldFor(view, [buy], 'Iron')).toBe(view.economy.gold - cost);
  expect(goldFor(view, [buy], 'Machines')).toBe(view.economy.gold);
  expect(freeExportableResource(view, [{ type: 'MarketSell', kind: 'Steel', amount: 15 }], 'Steel')).toBe(25);
});

it('an offer shows the market’s price for the same amount', () => {
  const view = open();
  const price = marketPrice(view, 'Machines', 30)!;
  expect(price.buy).toBeGreaterThan(price.sell);
  expect(mutuallyRevealedResources(view, 1)).toContain('Machines');
  expect(marketPrice({ ...view, market: undefined }, 'Machines', 30)).toBeNull();
  // No comparison past what the market trades in a turn, rather than the price of less.
  expect(marketPrice(view, 'Iron', MOST_A_TURN)).not.toBeNull();
  for (const amount of [MOST_A_TURN + 1, 100]) expect(marketPrice(view, 'Iron', amount)).toBeNull();
});

it('a material you lack the technology for says which one, and can’t be chosen', () => {
  open({ techs: ['BronzeWorking', 'Mining', 'IronWorking'] });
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

it('says how to get more of a material: the market, a deal, or a trade for the Inca', () => {
  expect(howToGet(open(), 'Iron')).toBe('buy Iron at the world market');
  expect(howToGet(open({ techs: ['BronzeWorking', 'Mining', 'IronWorking'] }), 'Machines', 'it')).toBe('buy it in a deal');
  expect(howToGet(open({ faction: 'Inca' }), 'Iron')).toBe('trade for Iron in a deal');
});

it('the sale form says which build the sale makes wait, and nothing while you buy (#5136)', () => {
  open({ change: (s) => { s.players[0]!.stock = { Munitions: 15 }; s.cities[0]!.productionQueue = [{ kind: 'Unit', unit: 'Musketman' }]; } });
  pick('Munitions');
  const stops = () => host.querySelector('[data-testid=market-stops]')?.textContent?.replace(/\u00a0/g, ' ') ?? null;
  expect(stops()).toBeNull();
  click(button('Sell'));
  expect(stops()).toBe('If you sell 10 Munitions, Berlin can’t start its Musketman this turn.');
  type('Munitions to sell', '5');
  expect(stops()).toBeNull();
  // More than you have is refused, and that is all it says.
  type('Munitions to sell', '16');
  expect(stops()).toBeNull();
  type('Munitions to sell', '6');
  expect(stops()).toContain('If you sell 6 Munitions, Berlin');
});
