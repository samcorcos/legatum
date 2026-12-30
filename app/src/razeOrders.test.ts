import { describe, expect, it } from 'vitest';
import { captureBounty } from './foreignCity';
import { razeStep, withRaze, withoutRaze } from './razeOrders';
import type { Order, PlayerView } from './types';

const build: Order = { type: 'SetProductionQueue', city: 4, queue: [] };

describe('the raze toggle', () => {
  it('steps off, starting, on and stopping from the city and this turn\'s order', () => {
    expect(razeStep({ id: 4, razing: false }, [])).toBe('off');
    expect(razeStep({ id: 4, razing: false }, withRaze([], 4, true))).toBe('starting');
    expect(razeStep({ id: 4, razing: true }, [])).toBe('on');
    expect(razeStep({ id: 4, razing: true }, withRaze([], 4, false))).toBe('stopping');
    // Another city's order does not move this one.
    expect(razeStep({ id: 4, razing: false }, withRaze([], 5, true))).toBe('off');
  });

  it('keeps one raze order per city and Undo takes back only that city\'s', () => {
    const orders = withRaze(withRaze([build, { type: 'Raze', city: 5, razing: true }], 4, true), 4, false);
    expect(orders.filter((o) => o.type === 'Raze')).toEqual([{ type: 'Raze', city: 5, razing: true }, { type: 'Raze', city: 4, razing: false }]);
    expect(withoutRaze(orders, 4)).toEqual([build, { type: 'Raze', city: 5, razing: true }]);
  });
});

describe('a capture bounty', () => {
  const view = { me: 1, players: [{ id: 1, faction: 'Sparta' }], economy: { gold: 100 } } as unknown as PlayerView;
  it('shows what taking a rival city pays, and your own only once it is worth defending over', () => {
    expect(captureBounty(view, { owner: 2, visible: true, capture_bounty: 12 })).toBe(12);
    expect(captureBounty(view, { owner: 1, visible: true, capture_bounty: 12 })).toBeNull();
    expect(captureBounty(view, { owner: 1, visible: true, capture_bounty: 40 })).toBe(40);
    expect(captureBounty(view, { owner: 2, visible: false, capture_bounty: 12 })).toBeNull();
    expect(captureBounty(view, { owner: 2, visible: true, capture_bounty: null })).toBeNull();
  });
});
