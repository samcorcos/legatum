import { describe, expect, it } from 'vitest';
import { laneDrop } from './laneDrop';

const box = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom });

describe('laneDrop', () => {
  // The measured case: 1000x600, eight empires. The card is at x 352–648 and the ribbon starts at x 487.
  const ribbon = box(487, 62, 984, 126);
  it('moves the card under a ribbon that reaches over it', () => {
    expect(laneDrop(box(352, 72, 648, 220), ribbon)).toBe(62);
  });
  it('gives the same answer once the card has moved', () => {
    expect(laneDrop(box(352, 134, 648, 282), ribbon, 62)).toBe(62);
  });
  it('leaves the card alone beside a short ribbon', () => {
    expect(laneDrop(box(352, 72, 648, 220), box(760, 62, 984, 126))).toBe(0);
  });
  it('leaves the card alone when it already starts below the ribbon', () => {
    expect(laneDrop(box(8, 160, 472, 300), ribbon)).toBe(0);
  });
});
