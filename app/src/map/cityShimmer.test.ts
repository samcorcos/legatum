import { describe, expect, it } from 'vitest';
import { CITY_SHIMMER_MS, SHIMMER_WAIT_MS, cityShimmer } from './cityShimmer';

describe('the shimmer on a mission’s city', () => {
  it('waits for the camera, closes in on the tile, crosses it with light, and ends', () => {
    expect(cityShimmer(SHIMMER_WAIT_MS - 1, false)).toBeNull();
    expect(cityShimmer(SHIMMER_WAIT_MS + 50, false)!.scale).toBeGreaterThan(2);
    const crossing = cityShimmer(SHIMMER_WAIT_MS + 1200, false)!;
    expect(crossing).toMatchObject({ scale: 1, alpha: 1 });
    expect(crossing.sweep).toBeGreaterThan(0);
    expect(cityShimmer(CITY_SHIMMER_MS - 1, false)!.alpha).toBeLessThan(0.05);
    expect(cityShimmer(CITY_SHIMMER_MS, false)).toBeNull();
  });
  it('is a still ring for the same time with motion off', () => {
    for (const ms of [0, 900, CITY_SHIMMER_MS - 1]) expect(cityShimmer(ms, true)).toEqual({ scale: 1, alpha: 1, sweep: null });
    expect(cityShimmer(CITY_SHIMMER_MS, true)).toBeNull();
  });
});
