import { describe, expect, it } from 'vitest';
import { captureBounty, celticCapture } from './foreignCity';
import { razeOffered, razeStep, withRaze, withoutRaze } from './razeOrders';
import type { CityView, Order, PlayerView } from './types';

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

  it('offers Raze only on a captured city, and never on an original capital (rules 160)', () => {
    expect(razeOffered({ original_capital: false, detail: { captured: true } })).toBe('yes');
    expect(razeOffered({ original_capital: true, detail: { captured: true } })).toBe('capital');
    expect(razeOffered({ original_capital: false, detail: { captured: false } })).toBe('no');
    expect(razeOffered({ original_capital: false, detail: null })).toBe('no');
  });
});

describe('a Celtic capture', () => {
  const view = (faction: string, state = 'War') => ({ me: 1, team: 1, diplomacy: { relations: [{ a: 1, b: 2, state }] }, players: [{ id: 1, team: 1, faction }, { id: 2, team: 2, faction: 'Sparta' }] }) as unknown as PlayerView;
  const city = (o: Partial<CityView> = {}) => ({ owner: 2, population: 5, original_capital: false, founder: 2, ...o }) as CityView;

  it('burns a rival city for 60 Gold per population, but keeps an original capital', () => {
    expect(celticCapture(view('Celts'), city())).toEqual({ burns: true, gold: 300, line: 'Taking it burns it: +300 Gold' });
    expect(celticCapture(view('Celts'), city({ original_capital: true }))).toMatchObject({ burns: false, gold: 0 });
  });

  it('says nothing for other peoples, your own cities, or a city you founded', () => {
    expect(celticCapture(view('Sparta'), city())).toBeNull();
    expect(celticCapture(view('Celts'), city({ owner: 1 }))).toBeNull();
    expect(celticCapture(view('Celts'), city({ founder: 1 }))).toBeNull();
    // Limited wars: one freed for an owner you are not at War with goes home whole.
    expect(celticCapture(view('Celts'), city({ occupied_from: 1 }))).toBeNull();
    expect(celticCapture(view('Celts', 'Peace'), city({ occupied_from: 2 }))).toBeNull();
    expect(celticCapture(view('Celts'), city({ occupied_from: 2 }))).toMatchObject({ burns: true });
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
