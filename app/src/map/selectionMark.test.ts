import { describe, expect, it } from 'vitest';
import {
  ORDER_CONFIRM_MS,
  SELECT_BURST_MS,
  SELECT_ORBIT_MS,
  orderConfirmRing,
  selectionBreath,
  selectionBurst,
  selectionOrbit,
} from './selectionMark';

describe('selection mark', () => {
  it('bursts out from the tile and fades, then stops', () => {
    expect(selectionBurst(0)).toEqual({ scale: 1, alpha: 1 });
    const mid = selectionBurst(SELECT_BURST_MS / 2)!;
    expect(mid.scale).toBeGreaterThan(1);
    expect(mid.alpha).toBeCloseTo(0.5);
    expect(selectionBurst(SELECT_BURST_MS)).toBeNull();
    expect(selectionBurst(-1)).toBeNull();
  });

  it('holds still when motion is off', () => {
    expect(selectionBreath(1234, true)).toBe(0.5);
    expect(selectionBreath(1234, false)).toBeGreaterThanOrEqual(0);
    expect(selectionOrbit(1234, true)).toBeNull();
  });

  it('advances the orbital compass bead smoothly around 2π', () => {
    expect(selectionOrbit(0, false)).toBeCloseTo(0);
    expect(selectionOrbit(SELECT_ORBIT_MS / 4, false)).toBeCloseTo(Math.PI / 2);
    expect(selectionOrbit(SELECT_ORBIT_MS / 2, false)).toBeCloseTo(Math.PI);
    expect(selectionOrbit(SELECT_ORBIT_MS, false)).toBeCloseTo(0);
  });

  it('expands and fades an order confirmation ring, then stops', () => {
    const start = orderConfirmRing(0)!;
    const mid = orderConfirmRing(ORDER_CONFIRM_MS / 2)!;
    expect(start.scale).toBeCloseTo(0.42);
    expect(start.alpha).toBeCloseTo(0.9);
    expect(mid.scale).toBeGreaterThan(start.scale);
    expect(mid.alpha).toBeLessThan(start.alpha);
    expect(orderConfirmRing(ORDER_CONFIRM_MS)).toBeNull();
    expect(orderConfirmRing(-1)).toBeNull();
  });
});
