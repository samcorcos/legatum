import { describe, expect, it } from 'vitest';
import { ribbonCoversUnit } from './render';

describe('ribbonCoversUnit', () => {
  const ribbon = { x: 100, y: 200, w: 90, h: 15 };
  it('ignores the veteran itself and units clear of the ribbon', () => {
    expect(ribbonCoversUnit(ribbon, 1, [{ id: 1, pos: { q: 0, r: 0 }, rect: { x: 110, y: 150, w: 40, h: 60 } }])).toBe(false);
    expect(ribbonCoversUnit(ribbon, 1, [{ id: 2, pos: { q: 0, r: 2 }, rect: { x: 110, y: 260, w: 40, h: 60 } }])).toBe(false);
  });
  it('flags a neighbour whose roundel or figure the ribbon would cover', () => {
    expect(ribbonCoversUnit(ribbon, 1, [{ id: 2, pos: { q: 0, r: 1 }, rect: { x: 150, y: 205, w: 40, h: 60 } }])).toBe(true);
  });
});
