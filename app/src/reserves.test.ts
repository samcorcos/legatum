// What the works leave (`Order` `SetReserve`): the order, and the income a queued change gives this turn.
import { expect, it } from 'vitest';
import { setReserve, withReserves } from './reserves';
import { stockRow } from './test/stockFixture';
import type { Order, PlayerView } from './types';

const reserve = (kind: 'Steel' | 'Iron' | 'Coal', keep: number): Order => ({ type: 'SetReserve', kind, keep });
/** Two Forges and a Factory: 2 Iron make 2 Steel, and 1 Steel and 1 Oil make 1 Machines. */
const view = (over: Partial<PlayerView> = {}) => ({
  me: 0, players: [{ id: 0, faction: 'India' }], research: { known: ['Combustion'] }, cities: [],
  industry: { forge_cities: [1, 2], factory_cities: [1] },
  stockpiles: [
    stockRow('Iron', 20, { income: [['Iron near Agra', 3], ['Made into Steel', -2]] }),
    stockRow('Oil', 20, { income: [['Oil near Agra', 2], ['Made into Machines', -1]] }),
    stockRow('Steel', 12, { income: [['Made at your Forge', 2], ['Made into Machines', -1]] }),
    stockRow('Machines', 0, { income: [['Made at your Factory', 1]] }),
  ],
  ...over,
}) as unknown as PlayerView;
const rows = (orders: Order[], v = view(), rejected = new Set<number>()) =>
  Object.fromEntries(withReserves(v, orders, rejected).map((s) => [s.kind, [s.keep, s.income.total]]));

it('replaces the queued setting for a material, and drops one that changes nothing', () => {
  const row = stockRow('Steel', 12);
  const queued = setReserve([reserve('Iron', 0)], row, 20, 10);
  expect(queued).toEqual([reserve('Iron', 0), reserve('Steel', 20)]);
  expect(setReserve(queued, row, 30, 10)).toEqual([reserve('Iron', 0), reserve('Steel', 30)]);
  expect(setReserve([...queued, reserve('Coal', 20)], row, 30, 10)).toEqual([reserve('Iron', 0), reserve('Steel', 30), reserve('Coal', 20)]);
  expect(setReserve(queued, row, 10, 10)).toEqual([reserve('Iron', 0)]);
});

it('keeps the core\'s own rows until a setting changes', () => {
  const v = view();
  expect(withReserves(v, [], new Set())).toBe(v.stockpiles);
  expect(withReserves(v, [reserve('Steel', 10)], new Set())).toBe(v.stockpiles);
  // A refused order changes nothing.
  expect(withReserves(v, [reserve('Steel', 50)], new Set([0]))).toBe(v.stockpiles);
});

it('counts a Peace payment once: its income row is all that lowers what the works can use', () => {
  // 12 Iron held, nothing mined, 1 to pay and 10 kept: one Steel can still be made.
  const iron = { ...stockRow('Iron', 12, { income: [['Peace terms with the Romans', -1], ['Made into Steel', -1]] }), peace_reserve: 1 };
  const v = view({ stockpiles: [iron, ...view().stockpiles!.slice(1)] });
  expect(rows([reserve('Steel', 0)], v).Iron).toEqual([10, -2]);
});

it('takes a sale off before the works run, and leaves them what a Peace brings only next turn', () => {
  const sell: Order = { type: 'MarketSell', kind: 'Iron', amount: 12 };
  // 20 Iron, 12 sold and 3 coming in leave 1 above the 10 kept: one Forge works.
  expect(rows([sell])).toMatchObject({ Iron: [10, 2], Steel: [10, 0] });
  expect(withReserves(view(), [sell], new Set([0]))).toEqual(view().stockpiles);
  const paid = view({ stockpiles: [stockRow('Iron', 10, { income: [['Peace terms with the Romans', 5]] }), ...view().stockpiles!.slice(1)] });
  expect(rows([{ ...sell, kind: 'Oil', amount: 1 } as Order], paid).Iron).toEqual([10, 5]);
});

it('shows at once what a higher setting saves', () => {
  // 12 Steel and 2 made leave none above 20, so the Factory rests and its Oil stays too.
  expect(rows([reserve('Steel', 20)])).toEqual({ Iron: [10, 1], Oil: [10, 2], Steel: [20, 2], Machines: [10, 0] });
  // 20 Iron and 3 coming in are all kept, so the Forges stop; the Factory still has 2 Steel to use.
  expect(rows([reserve('Iron', 30)])).toEqual({ Iron: [30, 3], Oil: [10, 1], Steel: [10, -1], Machines: [10, 1] });
  // Leaving less changes nothing while the works already run flat out.
  expect(rows([reserve('Iron', 0)])).toEqual({ Iron: [0, 1], Oil: [10, 1], Steel: [10, 1], Machines: [10, 1] });
});
