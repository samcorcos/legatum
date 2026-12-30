// @vitest-environment happy-dom
// The world market tab against the real engine: its forecasts are what the turn then does, a short order is never
// silent, and the report's button opens the ticket on what is still missing.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { formatEvents, contextFromViews } from '../format';
import { freeExportableResource, freeGold, mutuallyRevealedResources } from '../deals';
import { goldFor, handOrder, marketPrice, priceText, sellable, suggestedLimit } from '../market';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient } from '../test/fixtureEngine';
import { marketState } from '../test/marketState';
import type { Order, PlayerView } from '../types';
import { WorldMarket } from './WorldMarket';

let host: HTMLDivElement, root: Root, client: FixtureClient;

function Screen() {
  const s = useGame();
  return <WorldMarket view={s.views![0]!} orders={s.orders[0]!} errors={s.errors[0]!} />;
}
function open(options: Parameters<typeof marketState>[0] = {}): PlayerView {
  client = new FixtureClient();
  client.load(coreFixture(marketState(options)));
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
    expect(forecast()).toBe(`40 Machines, about ${cost.toLocaleString('en-US')} Gold. You get all 40 unless other empires’ orders push the cost above your limit of ${limit.toLocaleString('en-US')} Gold.`);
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

  it('says so before ordering when the limit is too low for all of it, and says it again in the report', () => {
    const before = open();
    pick('Machines');
    type('Machines to buy', '100');
    type('Most Gold you’ll pay', '1000');
    const expected = Number(/about ([\d,]+) Machines, not 100/.exec(forecast())![1]);
    expect(expected).toBeGreaterThan(0);
    expect(button(/^Buy up to 100 Machines/)).toBeTruthy();
    submit();
    const { lines } = report(before, { 0: orders() });
    const line = lines.find((l) => l.weight === 2)!;
    expect(line.text).toMatch(new RegExp(`^You got ${expected} of 100 Machines for \\d+ Gold\\. 100 would have cost more than your limit of 1000 Gold\\. Buy ${100 - expected} more\\.$`));
    expect(line).toMatchObject({ tone: 'bad', buyMore: { kind: 'Machines', amount: 100 - expected } });
    act(() => useGame.setState({ orders: [[]], marketDraft: { ...line.buyMore!, side: 'buy' } }));
    expect(host.querySelector<HTMLInputElement>('input[aria-label="Machines to buy"]')!.value).toBe(String(100 - expected));
    submit();
    expect(orders()).toMatchObject([{ type: 'MarketBuy', amount: 100 - expected }]);
    expect(useGame.getState().marketDraft).toEqual({ kind: 'Machines' });
    expect(text()).toContain(`Ordered: ${100 - expected} Machines`);
  });

  it('names a rival that bought too only once you have met it', () => {
    const rival: Order[] = [{ type: 'MarketBuy', kind: 'Machines', amount: 60, max_gold: 6_000 }];
    for (const meet of [true, false]) {
      const before = open({ rivalHuman: true, meet });
      pick('Machines');
      type('Machines to buy', '40');
      submit();
      const line = report(before, { 0: orders(), 1: rival }).lines.find((l) => l.weight === 2)!;
      expect(line.text).toContain(meet ? 'Rome bought too, and' : 'Other empires bought too, and');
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
    expect(report(before, { 0: orders() }).lines.map((l) => l.text)).toContain(`You sold 30 Iron for ${gold} Gold`);
  });

  it('the standing rule says what it sells this turn, does it, and pauses while you buy', () => {
    const before = open();
    pick('Iron');
    type('Sell all Iron above', '100');
    click(host.querySelector('[data-testid=market-standing] input[type=checkbox]')!);
    expect(orders()).toEqual([{ type: 'SetSellAbove', kind: 'Iron', above: 100 }]);
    const says = host.querySelector('[data-testid=market-standing-forecast]')!.textContent!.replace(/\u00a0/g, ' ');
    const [, sold, gold] = /This turn: (\d+) Iron for about (\d+) Gold/.exec(says)!;
    expect(text()).toContain('Your buildings use Iron above 10.');
    submit();
    expect(host.querySelector('[data-testid=market-standing-forecast]')!.textContent).toContain('Paused this turn');
    const { after, lines } = report(before, { 0: orders().filter((o) => o.type === 'SetSellAbove') });
    expect(lines.map((l) => l.text).join('\n')).toMatch(new RegExp(`Your standing sale sold ${sold}( of \\d+)? Iron for ${gold} Gold`));
    // Turning it off again is an order; turning it back on is none.
    act(() => useGame.setState({ views: [after], orders: [[]], errors: [[]] }));
    const box = () => host.querySelector('[data-testid=market-standing] input[type=checkbox]')!;
    click(box());
    expect(orders()).toEqual([{ type: 'SetSellAbove', kind: 'Iron', above: null }]);
    click(box());
    expect(orders()).toEqual([]);
  });

  it('queued orders leave less to sell', () => {
    const view = open();
    const row = view.market!.find((m) => m.kind === 'Iron')!;
    expect(sellable(view, [], [], row)).toBe(row.can_sell);
    const offer: Order = { type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 25 }] };
    expect(sellable(view, [offer], [], row)).toBe(row.can_sell - 25);
  });
});

it('counts a market order against the Gold and the materials other orders can use', () => {
  const view = open();
  const buy: Order = { type: 'MarketBuy', kind: 'Machines', amount: 10, max_gold: 900 };
  expect(freeGold(view, [buy])).toBe(view.economy.gold - 900);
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

it('the Inca read one line and get no orders', () => {
  open({ faction: 'Inca' });
  expect(text()).toBe('The Inca use no Gold, so they can’t use the world market. Trade materials with other empires in deals.');
});

it('prices keep the digits that matter', () => {
  expect([64, 1_920, 9_999, 124_000].map(priceText)).toEqual(['0.64', '19.2', '100', '1,240']);
});
