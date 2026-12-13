import { describe, expect, it } from 'vitest';
import { clearBand, MIN_CARD_BAND } from './clearBand';

const area = { left: 0, right: 1000, top: 0, bottom: 600 };

describe('clearBand', () => {
  it('finds the tall band beside a centred legend that blocks the middle column', () => {
    // 1000x600: top bar across the top, lens legend + minimap in the middle, dock at the bottom.
    const obstacles = [
      { left: 0, right: 1000, top: 0, bottom: 44 },
      { left: 340, right: 660, top: 90, bottom: 560 },
      { left: 0, right: 1000, top: 540, bottom: 600 },
    ];
    const band = clearBand(area, 320, obstacles, 500)!;
    expect(band).not.toBeNull();
    expect(band.bottom - band.top).toBeGreaterThanOrEqual(MIN_CARD_BAND);
    for (const o of obstacles) expect(band.right <= o.left || band.left >= o.right || band.bottom <= o.top || band.top >= o.bottom).toBe(true);
  });

  it('prefers the column nearest the hex when bands tie', () => {
    const band = clearBand(area, 300, [], 900)!;
    expect(band.left).toBeGreaterThan(500);
  });

  it('gives up when nothing is tall enough', () => {
    expect(clearBand(area, 320, [{ left: 0, right: 1000, top: 100, bottom: 500 }], 500)).toBeNull();
  });
});
