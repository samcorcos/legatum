// What the works leave (`Order` `SetReserve`): the order, and the income a queued change gives this turn.
import { beforeAll, expect, it } from 'vitest';
import { setReserve, withWorksIncome } from './reserves';
import { stockRow } from './test/stockFixture';
import type { Order, PlayerView } from './types';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });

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
const planned = (orders: Order[], v = view()) => withWorksIncome(v, orders, v.stockpiles!.map((s) => {
  const order = orders.find((o) => o.type === 'SetReserve' && o.kind === s.kind);
  return order?.type === 'SetReserve' ? { ...s, keep: order.keep } : s;
}));
const rows = (orders: Order[], v = view()) => Object.fromEntries(planned(orders, v).map((s) => [s.kind, [s.keep, s.income.total]]));

it('replaces the queued setting for a material, and drops one that changes nothing', () => {
  const row = stockRow('Steel', 12);
  const queued = setReserve([reserve('Iron', 0)], row, 20, 10);
  expect(queued).toEqual([reserve('Iron', 0), reserve('Steel', 20)]);
  expect(setReserve(queued, row, 30, 10)).toEqual([reserve('Iron', 0), reserve('Steel', 30)]);
  expect(setReserve([...queued, reserve('Coal', 20)], row, 30, 10)).toEqual([reserve('Iron', 0), reserve('Steel', 30), reserve('Coal', 20)]);
  expect(setReserve(queued, row, 10, 10)).toEqual([reserve('Iron', 0)]);
});

it('keeps the core\'s own rows until an order changes what the works can use', () => {
  const v = view(), stock = v.stockpiles!;
  expect(withWorksIncome(v, [], stock)).toBe(stock);
  const same = stock.map((s) => ({ ...s }));
  expect(withWorksIncome(v, [reserve('Steel', 10)], same)).toBe(same);
});

it('counts a Peace payment once: its income row is all that lowers what the works can use', () => {
  // 12 Iron held, nothing mined, 1 to pay and 10 kept: one Steel can still be made.
  const iron = { ...stockRow('Iron', 12, { income: [['Peace terms with the Romans', -1], ['Made into Steel', -1]] }), peace_reserve: 1 };
  const v = view({ stockpiles: [iron, ...view().stockpiles!.slice(1)] });
  expect(rows([reserve('Steel', 0)], v).Iron).toEqual([10, -2]);
});

it('works do not run on a Peace payment that comes in', () => {
  // 7 Iron held, 3 mined and 5 paid to you: 10 is all the Forges find, so they rest, as in the core.
  const iron = stockRow('Iron', 7, { income: [['Iron near Agra', 3], ['Peace terms with the Romans', 5]] });
  const v = view({ stockpiles: [iron, ...view().stockpiles!.slice(1)] });
  expect(rows([reserve('Steel', 0)], v).Iron).toEqual([10, 8]);
});

it('shows at once what a higher setting saves', () => {
  // 12 Steel and 2 made leave none above 20, so the Factory rests and its Oil stays too.
  expect(rows([reserve('Steel', 20)])).toEqual({ Iron: [10, 1], Oil: [10, 2], Steel: [20, 2], Machines: [10, 0] });
  // 20 Iron and 3 coming in are all kept, so the Forges stop; the Factory still has 2 Steel to use.
  expect(rows([reserve('Iron', 30)])).toEqual({ Iron: [30, 3], Oil: [10, 1], Steel: [10, -1], Machines: [10, 1] });
  // Leaving less changes nothing while the works already run flat out.
  expect(rows([reserve('Iron', 0)])).toEqual({ Iron: [0, 1], Oil: [10, 1], Steel: [10, 1], Machines: [10, 1] });
});
