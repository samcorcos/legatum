import { describe, expect, it } from 'vitest';
import { improvementPlaceNote } from './tilePickers';

const z = { food: 0, production: 0, gold: 0, science: 0 };

describe('improvementPlaceNote', () => {
  it('shows before → after yields without repeating "here"', () => {
    expect(improvementPlaceNote('Farm', 'build', 'Rome', { terrain: 'Grassland' }, { ...z, food: 2 }))
      .toBe('Farm: Food 2 → 4. Click to build it here.');
    expect(improvementPlaceNote('Mine', 'buy', 'Rome', { terrain: 'Hills' }, { ...z, production: 1 }))
      .toBe('Mine: Production 2 → 3. Click to buy it here.');
    expect(improvementPlaceNote('Aquaculture', 'queue', 'Rome', { terrain: 'Coast' }, { ...z, food: 2 }))
      .toBe('Aquaculture: Food 1 → 3. Click to queue it here.');
  });

  it('applies Egypt Nile rounding to before and after totals', () => {
    // Plains raw Food 1 -> Nile 1; +1 raw Food -> raw 2 -> Nile 3.
    expect(improvementPlaceNote('Farm', 'build', 'Egypt', { terrain: 'Plains' }, { ...z, food: 1 }))
      .toBe('Farm: Food 1 → 3. Click to build it here.');
  });
});
