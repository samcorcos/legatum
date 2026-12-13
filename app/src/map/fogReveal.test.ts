import { describe, expect, it } from 'vitest';
import { FOG_REVEAL_MS, MAX_FOG_REVEAL_TILES, fogRevealAlpha, newlyExploredHexes } from './fogReveal';

const makeView = (me: number, turn: number, width: number, height: number, explored: number[]) => {
  const set = new Set(explored);
  return {
    me,
    turn,
    width,
    height,
    tiles: Array.from({ length: width * height }, (_, i) => ({ explored: set.has(i) })) as never[],
  };
};

describe('fogReveal', () => {
  it('detects newly explored hexes on the same seat and map', () => {
    const prev = makeView(0, 1, 4, 4, [0, 1]);
    const next = makeView(0, 2, 4, 4, [0, 1, 2, 5]);
    const hexes = newlyExploredHexes(prev, next);
    expect(hexes).toHaveLength(2);
  });

  it('returns empty on initial load, seat switch, rollback, or bulk reveal', () => {
    const prev = makeView(0, 2, 10, 10, [0]);
    expect(newlyExploredHexes(null, prev)).toEqual([]);
    expect(newlyExploredHexes(prev, makeView(1, 2, 10, 10, [0, 1]))).toEqual([]);
    expect(newlyExploredHexes(prev, makeView(0, 1, 10, 10, [0, 1]))).toEqual([]);
    const bulk = Array.from({ length: MAX_FOG_REVEAL_TILES + 2 }, (_, i) => i);
    expect(newlyExploredHexes(prev, makeView(0, 3, 10, 10, bulk))).toEqual([]);
  });

  it('fades smoothly and stops at FOG_REVEAL_MS', () => {
    expect(fogRevealAlpha(0)).toBeCloseTo(0.85);
    const mid = fogRevealAlpha(FOG_REVEAL_MS / 2)!;
    expect(mid).toBeGreaterThan(0);
    expect(mid).toBeLessThan(0.85);
    expect(fogRevealAlpha(FOG_REVEAL_MS)).toBeNull();
    expect(fogRevealAlpha(-1)).toBeNull();
  });
});
