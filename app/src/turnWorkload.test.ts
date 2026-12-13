import { expect, it } from 'vitest';
import { TurnWorkload, workloadFor } from './turnWorkload';
import type { Order, PlayerView } from './types';
import type { State } from './store';

const view = {
  me: 0, turn: 8, players: [{ id: 0, alive: true, is_human: true }],
  cities: [{ owner: 0 }, { owner: 1 }], units: [{ owner: 1 }, { owner: 0 }, { owner: 0 }],
} as PlayerView;

it('counts edits separately from the orders they produce and keeps retries out of automation totals', () => {
  const w = new TurnWorkload();
  const skip: Order = { type: 'SkipUnit', unit: 0 };
  const auto: Order = { type: 'SkipUnit', unit: 1 };
  w.edit([skip, { type: 'SetProductionQueue', city: 1, queue: [] }], true, false);
  w.edit([], false, true);
  w.edit([], false, false); // Reordering is an edit, but leaves the same orders.
  w.edit([{ type: 'BuyCity', city: 3 }], false, false);
  w.cityOpened();
  w.prompted();
  w.planned([skip], [skip, auto]);
  w.planned([skip, auto], [skip, auto]);
  expect(w.summary(view, [skip, auto])).toMatchObject({
    order_edits: 4, purchase_edits: 1, skips: 1, production_edits: 1, unit_edits: 1, invalid_edits: 1,
    cancellations: 1, automated_orders: 1, cities: 1, units: 2, city_opens: 1, end_turn_prompts: 1,
  });
  expect(w.summary(view, [skip, { ...auto }]).automated_orders).toBe(0);
});

it('attributes only solo human turns and starts fresh when the same turn is reloaded', () => {
  const s = { client: { kind: 'wasm' }, screen: 'game', seat: 0, humans: [0], views: [view],
    observer: { active: false }, spectator: { watching: false } } as State;
  const w = workloadFor(s)!;
  w.prompted();
  expect(workloadFor({ ...s })).toBe(w);
  const loaded = workloadFor({ ...s, views: [{ ...view }] })!;
  loaded.markPartial();
  expect(loaded.summary(view, [])).toMatchObject({ partial: true, end_turn_prompts: 0 });
  expect(w.summary(view, []).partial).toBeUndefined();
  expect(workloadFor({ ...s, views: [{ ...view, turn: 9 }] })!.summary(view, []).partial).toBeUndefined();
  expect(workloadFor({ ...s, humans: [0, 1] })).toBeUndefined();
  expect(workloadFor({ ...s, observer: { ...s.observer, active: true } })).toBeUndefined();
  expect(workloadFor({ ...s, views: [{ ...view, continued_after_victory: true }] })).toBeUndefined();
  expect(workloadFor({ ...s, views: [{ ...view, finished: true }] })).toBeUndefined();
});
