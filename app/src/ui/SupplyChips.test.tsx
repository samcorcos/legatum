// @vitest-environment happy-dom
// The top-bar chips (pillar 5: no hidden math): what is free now, what comes in, and where from.
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it, vi } from 'vitest';
import { eraResource } from '../resources';
import { stockRow } from '../test/stockFixture';
import type { CityView, Order, OrderError, PlayerView, ProductionOption, StockpileView } from '../types';
import { StockpileTip, heldLines, SupplyChips, SupplyIcon, chipStockpiles, stockpileChips } from './SupplyChips';

const pikeman = { kind: 'Unit', unit: 'Pikeman' } as const;

/** A view of seat 0 in `era` (0-based) with one city and these stockpiles. */
function view(era: number, stockpiles: StockpileView[], city: Partial<CityView['detail'] & object> = {}, over: Partial<PlayerView> = {}): PlayerView {
  return {
    me: 0, width: 8, height: 8, research: { era, known: [] }, stockpiles, units: [], tiles: [],
    economy: { gold: 1000 },
    players: [{ id: 0, name: 'Ada', faction: 'India', team: 0, era: era + 1, alive: true }],
    cities: [{ id: 1, owner: 0, name: 'Astra', pos: { q: 0, r: 0 }, detail: { producing: null, production_queue: [], buildings: [], options: [], ...city } }],
    ...over,
  } as unknown as PlayerView;
}
const dom = (markup: string) => { const el = document.createElement('div'); el.innerHTML = markup; return el; };

it('the era table gives each era its resource', () => {
  expect(([0, 1, 2, 3, 4, 5, 6, 7, 8] as const).map(eraResource)).toEqual([null, 'Iron', 'Iron', 'Niter', 'Coal', 'Oil', 'Oil', 'Oil', 'Silicon']);
});

it('a chip shows what is free now with its income beside it', () => {
  const v = view(2, [stockRow('Iron', 26, { aside: 10, income: 3 }), stockRow('Niter', 0)]);
  const root = dom(renderToStaticMarkup(<SupplyChips view={v} />));
  expect(root.querySelector('[data-testid="supply-Iron"]')?.textContent).toBe('16');
  expect(root.querySelector('.supply-iron .supply-income')?.textContent).toBe('+3');
  expect(root.querySelector('.supply-iron')?.classList.contains('supply-era')).toBe(true);
  expect(stockpileChips(v)[0]!.label).toBe('Iron: 16 free, +3 a turn');
  // An empty stock is no alarm, and no income says nothing.
  const niter = root.querySelector('.supply-niter')!;
  expect(niter.querySelector('b')?.textContent).toBe('0');
  expect(niter.querySelector('.supply-income')).toBeNull();
  expect(niter.classList.contains('supply-short')).toBe(false);
  expect(niter.querySelector('.supply-alert')).toBeNull();
});

it('shows only revealed resources, and none before the first city', () => {
  const rows = [stockRow('Iron', 4), stockRow('Coal', 0, { revealed: false, revealed_by: 'Industrialization' })];
  expect(chipStockpiles(view(2, rows)).map((s) => s.kind)).toEqual(['Iron']);
  expect(chipStockpiles(view(2, rows, {}, { cities: [] }))).toEqual([]);
});

it('shows a good that a building waits for, before you have any', () => {
  const fab = (waits: boolean) => stockRow('Microchips', 0, { works: { standing: 1, running: 0, ...(waits ? { waits_for: 'Machines' as const } : {}) } });
  const kinds = (waits: boolean) => chipStockpiles(view(7, [stockRow('Machines', 0), fab(waits)])).map((s) => s.kind);
  expect(kinds(false)).not.toContain('Machines');
  expect(kinds(true)).toContain('Machines');
});

it('all nine materials have a chip, and more than five close up', () => {
  const kinds = ['Iron', 'Niter', 'Coal', 'Oil', 'Silicon', 'Steel', 'Munitions', 'Machines', 'Microchips'] as const;
  const root = dom(renderToStaticMarkup(<SupplyChips view={view(7, kinds.map((k) => stockRow(k, 120, { income: 4 })))} />));
  expect([...root.querySelectorAll('.supply-stat b')].map((b) => b.getAttribute('data-testid'))).toEqual(kinds.map((k) => `supply-${k}`));
  expect(root.querySelector('.supplies')!.classList.contains('many')).toBe(true);
});

it('on touch, more than five chips also come as one button, which says when one is short', () => {
  vi.stubGlobal('matchMedia', (q: string) => ({ matches: q.includes('coarse') }));
  try {
    const kinds = ['Iron', 'Niter', 'Coal', 'Oil', 'Silicon', 'Steel'] as const, rows = kinds.map((k) => stockRow(k, 4));
    const render = (n: number, errors: OrderError[] = []) => dom(renderToStaticMarkup(<SupplyChips view={view(7, rows.slice(0, n))} errors={errors} />)).querySelector('.materials-button');
    expect(render(5)).toBeNull();
    expect(render(6)!.textContent).toBe('Materials');
    expect(render(6)!.querySelector('.supply-alert')).toBeNull();
    expect(render(6, [{ index: 0, message: 'Needs 10 Iron: you have 4.' } as OrderError])!.querySelector('.supply-alert')).not.toBeNull();
  } finally { vi.unstubAllGlobals(); }
});

it('the tooltip buys the material, and sells it only while there is some to sell', () => {
  const links = (can_sell: number, orders: Order[] = []) => [...dom(renderToStaticMarkup(stockpileChips({ ...view(2, [stockRow('Iron', 26)]), market: [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell }] }, orders)[0]!.tip)).querySelectorAll('.market-links button')].map((b) => b.textContent);
  expect(links(26)).toEqual(['Buy Iron', 'Sell Iron']);
  expect(links(0)).toEqual(['Buy Iron']);
  // Some is free, but an offer promises it.
  expect(links(20, [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 20 }] }])).toEqual(['Buy Iron']);
  // A sale already ordered can still be changed.
  expect(links(20, [{ type: 'MarketSell', kind: 'Iron', amount: 20 }])).toEqual(['Buy Iron', 'Sell Iron']);
});

it('offers no trade and marks no shortage once nobody can give orders', () => {
  const option = { item: pikeman, cost: 60, resource_blocker: 'Needs 10 Iron: you have 4.' } as unknown as ProductionOption;
  const v = { ...view(2, [stockRow('Iron', 4)], { options: [option], production_queue: [pikeman] }), market: [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 4 }] } as PlayerView;
  const shown = (idle: boolean) => { const c = stockpileChips(v, [], [], idle)[0]!; return [c.blocked, dom(renderToStaticMarkup(c.tip)).querySelectorAll('.market-links button').length]; };
  expect([shown(false), shown(true)]).toEqual([[true, 2], [false, 0]]);
  const short = (finished: boolean) => dom(renderToStaticMarkup(<SupplyChips view={{ ...v, finished } as PlayerView} />)).querySelector('.supply-alert') !== null;
  expect([short(false), short(true)]).toEqual([true, false]);
});

it('the tooltip says what you have, what is set aside and one line per source', () => {
  const s = stockRow('Iron', 26, { aside: 10, income: [['Iron near Lugano, with a Mine', 3], ['Made into Steel', -1]], hint: 'Bring an Iron deposit inside your borders.' });
  const lines = [...dom(renderToStaticMarkup(<StockpileTip s={s} view={view(2, [s])} />)).querySelectorAll('.bd-title, .bd-row, .bd-note')].map((e) => e.textContent);
  expect(lines).toEqual(['Iron', 'You have26', 'Set aside for builds−10', 'Free to spend16', '+2 a turn', 'Iron near Lugano, with a Mine+3', 'Made into Steel−1']);
});

it('the tooltip lists each deposit with what is left and for how long, in place of its income line', () => {
  const at = { q: 1, r: 0 }, base = { hex: at, city: 1, mined: true, supply: 1, to_come: 9 };
  const s = stockRow('Niter', 5, { income: [['Niter near Astra, with a Saltpetre Works', 1], ['Niter near your land (needs a Saltpetre Works)', 0], ['Synthetic ammonia (Haber–Bosch)', 2]], deposits: [
    { ...base, ground: { size: 'Medium', left: 9 }, turns_left: 9 },
    { ...base, hex: { q: 2, r: 0 }, city: null, mined: false, supply: 0, to_come: 250, ground: { size: 'Vast', left: 250 } },
  ] });
  const root = dom(renderToStaticMarkup(<StockpileTip s={s} view={view(3, [s])} />));
  expect([...root.querySelectorAll('.bd-row')].map((e) => e.textContent)).toEqual(['You have5', '+3 a turn', 'Synthetic ammonia (Haber–Bosch)+2', 'Left in your ground259']);
  expect([...root.querySelectorAll('.deposit-row')].map((e) => [e.textContent, e.classList.contains('low')])).toEqual([['Near Astra+199 turns', true], ['In your land250needs Saltpetre Works', false]]);
});

it('the tooltip says what a Peace payment keeps back, with or without builds', () => {
  const lines = (aside: number) => heldLines({ ...stockRow('Iron', 26, { aside }), peace_reserve: 4 });
  expect(lines(0)).toEqual([['You have', 26], ['Kept for Peace terms', -4], ['Free to spend', 22]]);
  expect(lines(10)).toEqual([['You have', 26], ['Set aside for builds', -10], ['Kept for Peace terms', -4], ['Free to spend', 12]]);
});

it('a sale ordered this turn comes off what is free, and one the engine refuses does not', () => {
  const v = view(2, [stockRow('Iron', 160, { aside: 10 })]), sale: Order[] = [{ type: 'MarketSell', kind: 'Iron', amount: 40 }];
  const rows = (errors: OrderError[] = []) => { const c = stockpileChips(v, sale, errors)[0]!; return [c.free, [...dom(renderToStaticMarkup(c.tip)).querySelectorAll('.bd-row')].slice(0, 4).map((e) => e.textContent)]; };
  expect(rows()).toEqual([110, ['You have160', 'Set aside for builds−10', 'Selling this turn−40', 'Free to spend110']]);
  expect(rows([{ index: 0, message: 'You have 30 Iron free to sell.' }])[0]).toBe(150);
});

it('what the market rule will sell has its own line, outside what is free to spend', () => {
  const s = stockRow('Iron', 160, { aside: 10 });
  const lines = (ruleSells: number) => [...dom(renderToStaticMarkup(<StockpileTip s={s} view={view(2, [s])} ruleSells={ruleSells} />)).querySelectorAll('.bd-row')].map((e) => e.textContent);
  expect(lines(50)).toEqual(['You have160', 'Set aside for builds−10', 'Free to spend150', 'Your market rule will sell50']);
  expect(lines(0)).toEqual(['You have160', 'Set aside for builds−10', 'Free to spend150']);
});

it('the tooltip lists the builds that hold the material', () => {
  const s = { ...stockRow('Iron', 26, { aside: 10 }), set_aside_by: [{ city: 1, item: pikeman }] };
  const lines = [...dom(renderToStaticMarkup(<StockpileTip s={s} view={view(2, [s])} />)).querySelectorAll('.bd-row')].map((e) => e.textContent);
  expect(lines).toEqual(['You have26', 'Set aside for builds−10', 'Astra: Pikeman', 'Free to spend16']);
});

it('the tooltip gives the hint only when nothing comes in', () => {
  const s = stockRow('Niter', 0, { hint: 'Bring a Niter deposit inside your borders.' });
  const text = dom(renderToStaticMarkup(<StockpileTip s={s} view={view(2, [s])} />)).textContent;
  expect(text).toBe('NiterYou have0Bring a Niter deposit inside your borders.');
});

it('warns when something the player chose is waiting for the material, and only then', () => {
  const reason = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';
  const option = { item: pikeman, cost: 60, resource_blocker: reason } as unknown as ProductionOption;
  const stock = [stockRow('Iron', 4, { income: 2 })];
  // The city could build it, but the player has not asked.
  expect(stockpileChips(view(2, stock, { options: [option] }))[0]!.blocked).toBe(false);
  // First in the queue of a city with nothing in progress: the build waits for the Iron.
  const waiting = view(2, stock, { options: [option], production_queue: [pikeman] });
  expect(stockpileChips(waiting)[0]!.blocked).toBe(true);
  const chip = dom(renderToStaticMarkup(<SupplyChips view={waiting} />)).querySelector('.supply-iron')!;
  expect(chip.classList.contains('supply-short')).toBe(true);
  expect(chip.querySelector('.supply-alert')).not.toBeNull();
  // An order the core refused for want of it.
  const order: Order = { type: 'BuyItem', city: 1, item: pikeman };
  expect(stockpileChips(view(2, stock), [order], [{ index: 0, message: reason }])[0]!.blocked).toBe(true);
  expect(stockpileChips(view(2, stock), [order], [{ index: 0, message: 'Not enough Gold' }])[0]!.blocked).toBe(false);
});

it('a material you have none of and make nowhere has a chip while a chosen build waits for it (#5136)', () => {
  const musketman = { kind: 'Unit', unit: 'Musketman' } as const, reason = 'Needs 10 Munitions: you have 0.';
  const option = { item: musketman, cost: 60, resource_blocker: reason } as unknown as ProductionOption;
  const chips = (city: object, idle = false) => stockpileChips(view(4, [stockRow('Iron', 4), stockRow('Munitions', 0)], { options: [option], ...city }), [], [], idle).map((c) => [c.kind, c.blocked]);
  expect(chips({})).toEqual([['Iron', false]]);
  expect(chips({ production_queue: [musketman] })).toEqual([['Iron', false], ['Munitions', true]]);
  // Nobody here can give orders: no warning, and so no chip.
  expect(chips({ production_queue: [musketman] }, true)).toEqual([['Iron', false]]);
});

it('counts the builds and purchases queued this turn', () => {
  const option = { item: pikeman, cost: 60, buy_cost: 100, buy_blocker: null, resource_blocker: null } as unknown as ProductionOption;
  const v = view(2, [stockRow('Iron', 25)], { options: [option] });
  const free = (orders: Order[]) => stockpileChips(v, orders)[0]!.free;
  expect(free([])).toBe(25);
  expect(free([{ type: 'SetProduction', city: 1, item: pikeman }])).toBe(15);
  expect(free([{ type: 'SetProduction', city: 1, item: pikeman }, { type: 'BuyItem', city: 1, item: pikeman }])).toBe(5);
});

it('uses painted art at both sizes, so the materials read apart without their names', () => {
  for (const size of [16, 24]) for (const resource of ['Iron', 'Coal', 'Niter', 'Oil', 'Silicon', 'Steel', 'Machines']) {
    const chip = renderToStaticMarkup(<SupplyIcon resource={resource} size={size} />);
    expect(chip).toContain('supply-art');
    expect(chip).toContain(`alt="${resource}"`);
  }
});
