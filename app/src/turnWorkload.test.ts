import { afterEach, expect, it } from 'vitest';
import { setLocalEndpoint } from './remote';
import { continueWorkload, TurnWorkload, workloadFor } from './turnWorkload';
import type { Order, PlayerView } from './types';
import type { State } from './store';

const view = {
  me: 0, turn: 8, team: 0, players: [{ id: 0, team: 0, alive: true, is_human: true }, { id: 1, team: 1, alive: true }],
  cities: [{ owner: 0, pos: { q: 0, r: 0 } }, { owner: 1, pos: { q: 3, r: 0 } }],
  units: [{ id: 9, owner: 1, pos: { q: 3, r: 0 } }, { id: 0, owner: 0, military: true, pos: { q: 1, r: 0 } }, { id: 1, owner: 0, pos: { q: 1, r: 1 } }],
} as unknown as PlayerView;

afterEach(() => setLocalEndpoint(null));

it('counts edits separately from the orders they produce and keeps retries out of automation totals', () => {
  const w = new TurnWorkload();
  const skip: Order = { type: 'SkipUnit', unit: 0 };
  const auto: Order = { type: 'SkipUnit', unit: 1 };
  w.edit(view, [skip, { type: 'SetProductionQueue', city: 1, queue: [] }], true, false);
  w.edit(view, [], false, true);
  w.edit(view, [], false, false); // Reordering is an edit, but leaves the same orders.
  w.edit(view, [{ type: 'BuyCity', city: 3 }], false, false);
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

it('counts decisions by kind, and one edit of a group once', () => {
  const w = new TurnWorkload();
  const city = { q: 3, r: 0 };
  w.edit(view, [{ type: 'MoveUnit', unit: 0, to: city }, { type: 'MoveUnitPath', unit: 0, to: city, path: [city] }], false, false);
  w.edit(view, [{ type: 'RangedAttack', unit: 0, target: city }], false, false);
  w.edit(view, [{ type: 'MoveUnit', unit: 0, to: { q: 2, r: 2 } }], false, false);
  w.edit(view, [{ type: 'SetResearch', tech: 'Philosophy' }, { type: 'SkipUnit', unit: 1 }], false, false);
  w.edit(view, [{ type: 'PursueMission', chapter: 0, route: 0, city: 1 }], false, false);
  w.edit(view, [{ type: 'Action', action: { action: 'ChooseFreeTechs', techs: [] } }], false, false);
  w.edit(view, [], false, true);
  expect(w.summary(view, []).decisions).toEqual({
    builds: 0, purchases: 0, units: 2, attacks: 2, research: 2, diplomacy: 0, missions: 1, strategy: 0,
  });
});

it('counts both the host and guests of an online game, and goes on through new views of a turn', () => {
  const s = { client: { kind: 'remote' }, screen: 'game', seat: 0, humans: [0], views: [view],
    observer: { active: false }, spectator: { watching: false } } as State;
  // Guest (no local endpoint): counts planning and preserves counts across same-turn view updates.
  const guest = workloadFor(s)!;
  expect(guest).toBeDefined();
  guest.prompted();
  const guestNewer = { ...view };
  continueWorkload(view, guestNewer);
  expect(workloadFor({ ...s, views: [guestNewer] })).toBe(guest);
  expect(workloadFor({ ...s, views: [{ ...view, turn: 9 }] })).not.toBe(guest);

  // Host (local endpoint set): counts planning the same way.
  setLocalEndpoint({} as never);
  const hostView = { ...view };
  const host = workloadFor({ ...s, views: [hostView] })!;
  host.prompted();
  const newer = { ...hostView };
  continueWorkload(hostView, newer);
  expect(workloadFor({ ...s, views: [newer] })).toBe(host);
  expect(workloadFor({ ...s, views: [{ ...hostView, turn: 9 }] })).not.toBe(host);
});
