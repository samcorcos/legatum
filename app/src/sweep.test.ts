import { afterEach, describe, expect, it, vi } from 'vitest';
import { nearest, sweepNext, sweepOrder } from './sweep';
import { aircraftNeedingOrders } from './airWing';
import { nextUnitNeedingOrders } from './orders';
import { topDecision, nextDecision, pendingDecisions, queueOrder, reviewDecision, type PendingDecision } from './turnFlow';
import { airOrderLines, wingMarksFor } from './map/orderMarks';
import { fromOffset } from './hex';
import { useGame } from './store';
import type { AircraftView, CityView, Order, PlayerView, UnitView } from './types';

// The Return queue and the move-on after an order sweep the map (user, 2026-12-16), with no engine needed.

const at = (col: number, row: number) => fromOffset(col, row);

describe('the sweep', () => {
  const spots = [{ id: 7, at: at(9, 5) }, { id: 3, at: at(2, 5) }, { id: 5, at: at(10, 5) }, { id: 4, at: at(3, 5) }, { id: 6, at: at(9, 5) }];

  it('picks the same tile first, then the nearest, then the lowest id', () => {
    expect(nearest(spots, at(9, 5))?.id).toBe(6);
    expect(nearest(spots, at(4, 5))?.id).toBe(4);
    // Two at the same distance: the lower id wins, whatever the input order.
    expect(nearest([{ id: 9, at: at(4, 5) }, { id: 2, at: at(6, 5) }], at(5, 5))?.id).toBe(2);
    expect(nearest([{ id: 2, at: at(6, 5) }, { id: 9, at: at(4, 5) }], at(5, 5))?.id).toBe(2);
  });

  it('tours from the west edge across, the same way whatever the input order', () => {
    expect(sweepOrder(spots).map((s) => s.id)).toEqual([3, 4, 6, 7, 5]);
    expect(sweepOrder([...spots].reverse()).map((s) => s.id)).toEqual([3, 4, 6, 7, 5]);
  });

  it('steps along the tour past a waiting item, and wraps; an answered one goes to its nearest', () => {
    expect(sweepNext(spots, spots[1], spots[1].at)?.id).toBe(4);
    expect(sweepNext(spots, spots[2], spots[2].at)?.id).toBe(3);
    expect(sweepNext(spots, undefined, at(11, 5))?.id).toBe(5);
    expect(sweepNext(spots, undefined, null)?.id).toBe(3);
  });
});

const unit = (id: number, pos: { q: number; r: number }): UnitView => ({
  id, owner: 0, kind: 'Spearman', pos, hp: 100, moves_left: 2, max_moves: 2, goto: null, fortify: 0, strength: 20, ranged: 0, range: 0, military: true, upgrade_cost: null,
});
const city = (id: number, name: string, pos: { q: number; r: number }) => ({ id, owner: 0, name, pos, population: 3, hp: 200, max_hp: 200, strength: 20, is_capital: false, walls: false, great_works: [], visible: true, detail: null }) as CityView;
const bomber = (id: number, base: number): AircraftView => ({ id, owner: 0, kind: 'Bomber', city: base, hp: 100 });

/**
 * The maintainer's game: two Bombers (ids 20 and 22) in Bern on the west side, and a Spearman (id 21) far east.
 * By id the queue went Bomber, Spearman, Bomber; by the map the second Bomber comes next.
 */
function war(): PlayerView {
  return {
    me: 0, team: 0, turn: 40, finished: false, width: 30, height: 12,
    players: [{ id: 0, team: 0, faction: 'Rome', alive: true }],
    units: [unit(21, at(25, 6)), unit(23, at(5, 6))],
    cities: [city(1, 'Bern', at(4, 6)), city(2, 'Kyoto', at(26, 6))],
    aircraft: [bomber(20, 1), bomber(22, 1)],
    economy: { bankruptcy: null }, research: { available: [], queue: [] },
  } as unknown as PlayerView;
}

const decision = (kind: 'unit' | 'air', id: number, base?: number): PendingDecision => (kind === 'air' ? { kind, id, city: base, label: '' } : { kind, id, label: '' });

describe('the Return queue sweeps the map', () => {
  const list = [decision('unit', 21), decision('unit', 23), decision('air', 20, 1), decision('air', 22, 1)];

  it('two Bombers in one city are back to back, whether the first is answered or skipped', () => {
    const v = war();
    // Answered: the first Bomber has left the queue; the nearest waiting item is the Bomber in the same city.
    const answered = list.filter((d) => !(d.kind === 'air' && d.id === 20));
    expect(nextDecision(answered, { kind: 'air', id: 20 }, v)).toMatchObject({ kind: 'air', id: 22 });
    // Skipped (Return without an order): the tour still takes the same city's Bomber next.
    expect(nextDecision(list, { kind: 'air', id: 20 }, v)).toMatchObject({ kind: 'air', id: 22 });
  });

  it('a land unit in the same city, with an id between the two Bombers, does not split them', () => {
    const v = war();
    // The Spearman (id 21) stands in Bern itself, on the Bombers' tile; another (id 23) is beside it.
    v.units = [unit(21, at(4, 6)), unit(23, at(5, 6))];
    const here = [decision('unit', 21), decision('unit', 23), decision('air', 20, 1), decision('air', 22, 1)];
    // Answered: the other Bomber, not the Spearman standing in Bern with the lower id.
    expect(nextDecision(here.filter((d) => !(d.kind === 'air' && d.id === 20)), { kind: 'air', id: 20 }, v)).toMatchObject({ kind: 'air', id: 22 });
    expect(nextUnitNeedingOrders(v, [{ type: 'AirStrike', plane: 20, target: at(8, 6) }], 20)).toEqual({ kind: 'air', id: 22 });
    // Stepping past them: the tour keeps the two Bombers together.
    const seen: number[] = [];
    let cur: PendingDecision | null = topDecision(here, null, v);
    for (let i = 0; i < 4; i++) { seen.push((cur as { id: number }).id); cur = nextDecision(here, cur, v); }
    expect(seen).toEqual([20, 22, 21, 23]);
    // Without a kind to match, the lowest id still breaks the tie.
    expect(nearest([{ id: 21, at: at(4, 6), kind: 'unit' }, { id: 22, at: at(4, 6), kind: 'air' }], at(4, 6))?.id).toBe(21);
  });

  it('the next pick is the nearest remaining item, and the far side of the map comes last', () => {
    const v = war();
    // After both Bombers, the Spearman beside Bern, then the one by Kyoto.
    const left = list.filter((d) => d.kind !== 'air');
    expect(nextDecision(left, { kind: 'air', id: 22 }, v)).toMatchObject({ kind: 'unit', id: 23 });
    expect(nextDecision(left.filter((d) => 'id' in d && d.id !== 23), { kind: 'unit', id: 23 }, v)).toMatchObject({ kind: 'unit', id: 21 });
    // Stepping past every waiting item visits each once, west to east, then wraps.
    const seen: number[] = [];
    let cur: PendingDecision | null = topDecision(list, null, v);
    for (let i = 0; i < 5; i++) { seen.push((cur as { id: number }).id); cur = nextDecision(list, cur, v); }
    expect(seen).toEqual([20, 22, 23, 21, 20]);
  });

  it('breaks ties by id, so the order never depends on list order', () => {
    const v = war();
    v.units = [unit(31, at(6, 6)), unit(30, at(2, 6))]; // both 2 tiles from Bern
    v.aircraft = [bomber(20, 1)];
    const ties = [decision('unit', 31), decision('unit', 30)];
    expect(nextDecision(ties, { kind: 'air', id: 20 }, v)).toMatchObject({ id: 30 });
    expect(nextDecision([...ties].reverse(), { kind: 'air', id: 20 }, v)).toMatchObject({ id: 30 });
  });

  it('urgent classes still come first: a broken order outranks the nearest unit', () => {
    const v = war();
    const broken: PendingDecision = { kind: 'unit', id: 21, label: '', issue: 'blocked' };
    expect(nextDecision([broken, ...list.slice(1)], { kind: 'air', id: 20 }, v)).toBe(broken);
  });

  it('the move-on after an order sweeps the same way', () => {
    const v = war();
    expect(nextUnitNeedingOrders(v, [{ type: 'AirStrike', plane: 20, target: at(8, 6) }], 20)).toEqual({ kind: 'air', id: 22 });
    expect(nextUnitNeedingOrders(v, [{ type: 'SkipUnit', unit: 23 }], 23)).toEqual({ kind: 'air', id: 20 });
  });
});

describe('a strike answers the aircraft', () => {
  afterEach(() => { vi.useRealTimers(); useGame.setState(useGame.getInitialState(), true); });

  it('a struck, scouting or rebasing aircraft no longer needs orders, in the queue and the dock count', () => {
    const v = war();
    for (const order of [
      { type: 'AirStrike', plane: 20, target: at(8, 6) },
      { type: 'AirRecon', plane: 20, target: at(8, 6) },
      { type: 'Rebase', plane: 20, to: 2 },
    ] satisfies Order[]) {
      expect(aircraftNeedingOrders(v, [order], undefined).map((a) => a.plane.id)).toEqual([22]);
      expect(pendingDecisions(v, [order]).filter((d) => d.kind === 'air').map((d) => 'id' in d && d.id)).toEqual([22]);
    }
  });

  it('ordering a strike from the aircraft card moves on to the next aircraft, as a land unit order does', () => {
    vi.useFakeTimers();
    const v = war();
    useGame.setState({ views: [v], humans: [0], seat: 0, orders: [[]], errors: [[]], ready: [false], screen: 'game', selection: { kind: 'air', id: 20 } });
    useGame.getState().editOrders((o) => [...o, { type: 'AirStrike', plane: 20, target: at(8, 6) }]);
    useGame.getState().airAnswered(20);
    vi.advanceTimersByTime(120);
    expect(useGame.getState().selection).toEqual({ kind: 'air', id: 22 });
    // It opens as Return opens it: the aircraft's card is the picker's owner (nothing in reach here, so no picker).
    expect(useGame.getState().air).toEqual({ plane: 22, what: null, hover: null });
    // Skip this turn on the second Bomber moves on too: the Spearman beside Bern.
    useGame.getState().holdAir(22);
    vi.advanceTimersByTime(120);
    expect(useGame.getState().selection).toEqual({ kind: 'unit', id: 23 });
  });
});

describe('the end-turn dialog and the map follow the same queue', () => {
  const list = [decision('unit', 21), decision('unit', 23), decision('air', 20, 1), decision('air', 22, 1)];

  it('lists the decisions in the order the queue visits them, and goes to the selection while it still waits', () => {
    const v = war();
    expect(queueOrder(list, v).map((d) => 'id' in d && d.id)).toEqual([20, 22, 23, 21]);
    // Nothing selected: the start of the sweep, which is also the first line of the list.
    expect(reviewDecision(list, null, v)).toMatchObject({ kind: 'air', id: 20 });
    // The selected Spearman still needs orders: the button names it and goes back to it.
    expect(reviewDecision(list, { kind: 'unit', id: 21 }, v)).toMatchObject({ kind: 'unit', id: 21 });
    // An answered selection: the nearest waiting one.
    expect(reviewDecision(list.filter((d) => !('id' in d && d.id === 20)), { kind: 'air', id: 20 }, v)).toMatchObject({ kind: 'air', id: 22 });
  });

  it('a planned strike, recon or rebase leaves a line from the base, and every answer a badge on the wing', () => {
    const v = war();
    const strike: Order = { type: 'AirStrike', plane: 20, target: at(8, 6) };
    expect(airOrderLines(v, [strike], [])).toEqual([{ from: at(4, 6), to: at(8, 6), attack: true, air: 'strike', plane: 20 }]);
    expect(airOrderLines(v, [{ type: 'Rebase', plane: 22, to: 2 }], [])).toMatchObject([{ to: at(26, 6), air: 'rebase', attack: false }]);
    // A refused order draws no line; its wing says it needs fixing.
    expect(airOrderLines(v, [strike], [{ index: 0, message: 'no' }] as never)).toEqual([]);
    expect(wingMarksFor(v, [strike], [{ index: 0, message: 'no' }] as never, undefined).get(1)).toBe('invalid');
    expect(wingMarksFor(v, [strike], [], undefined).get(1)).toBe('ranged');
    // Skip this turn is an answer too; nothing answered, no badge.
    expect(wingMarksFor(v, [], [], { turn: 40, planes: [22] }).get(1)).toBe('skip');
    expect(wingMarksFor(v, [], [], undefined).has(1)).toBe(false);
  });
});
