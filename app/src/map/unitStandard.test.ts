import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { healthColor } from '../theme';
import { ATLAS } from './style';
import { drawUnitStandard, standardBox, type UnitStandard } from './unitStandard';

type Rect = { x: number; y: number; w: number; h: number; fill: unknown };
/** A canvas that keeps the bars drawn on it and counts the cloths. */
function stub() {
  const bars: Rect[] = [], cloths: { c: unknown; x: number; w: number }[] = [], state: Record<PropertyKey, unknown> = {};
  const ctx = new Proxy({
    fillRect: (x: number, y: number, w: number, h: number) => { bars.push({ x, y, w, h, fill: state.fillStyle }); },
    drawImage: (c: unknown, x: number, _y: number, w: number) => { cloths.push({ c, x, w }); },
    createLinearGradient: () => ({ addColorStop() {} }),
  }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? state[k] ?? (() => {}), set: (_, k, v) => { state[k] = v; return true; } });
  return { ctx: ctx as unknown as CanvasRenderingContext2D, bars, cloths };
}
const unit: UnitStandard = { symbol: 'faction-rome', color: '#8b2d2d', military: true, rank: null, hp: 100 };
const paint = (s: Partial<UnitStandard>, r = 10) => { const c = stub(); drawUnitStandard(c.ctx, { ...unit, ...s }, { x: 50, y: 50 }, r, 2); return c; };

describe('a unit\'s standard', () => {
  beforeEach(() => {
    vi.stubGlobal('document', { createElement: () => ({ width: 0, height: 0, getContext: () => stub().ctx }) });
    vi.stubGlobal('Path2D', class {});
  });
  afterEach(() => vi.unstubAllGlobals());

  it('has a plain pole at full health, and a bar as long as the health left once hurt', () => {
    expect(paint({}).bars.map((b) => b.fill)).toEqual([ATLAS.tone.ink]);
    const [, track, health] = paint({ hp: 40 }).bars;
    expect(health!.fill).toBe(healthColor(0.4));
    expect(health!.w / track!.w).toBeCloseTo(0.4);
  });

  it('turns its pole red when it will be lost, at full health too', () => {
    const fills = paint({ doomed: true }).bars.map((b) => b.fill);
    expect(fills[0]).toBe(ATLAS.tone.red);
    expect(fills.at(-1)).toBe(ATLAS.tone.red);
  });

  it('hangs an order on the right and a padlock on the left, both at once', () => {
    const { cloths } = paint({ left: 'mark-lock', order: { icon: 'mark-move', alarm: false } }), mid = cloths.map((c) => c.x + c.w / 2);
    const { half } = standardBox(10, null);
    expect(cloths).toHaveLength(3);
    expect(mid[0]).toBeGreaterThan(50 + half);
    expect(mid[1]).toBeLessThan(50 - half);
  });

  it('keeps its cloth when only its health changes, and has another for each size', () => {
    const cloth = (s: Partial<UnitStandard>, r?: number) => paint({ rank: 5, ...s }, r).cloths[0]!.c;
    expect(cloth({ hp: 30 })).toBe(cloth({ hp: 90 }));
    // The same size in whole pixels, but not the same picture.
    expect(cloth({}, 12.5)).not.toBe(cloth({}, 13));
  });

  it('hangs its rank on a dark hem below the symbol, which leaves as much of the empire’s color as a recruit has', () => {
    // #5030: thin lines over the color did not look like the gold insignia on the unit's page.
    const was = document.createElement, painted: ReturnType<typeof stub>[] = [];
    document.createElement = (() => ({ width: 0, height: 0, getContext: () => { const s = stub(); painted.push(s); return s.ctx; } })) as never;
    paint({ rank: 4, color: '#123456' }, 11);
    const hem = painted.flatMap((p) => p.bars).filter((b) => b.fill === ATLAS.tone.ink)[0]!;
    // The symbol's lowest line.
    expect(hem.y).toBeGreaterThanOrEqual(11 * 1.27);
    const { top, bottom } = standardBox(11, null);
    expect(hem.y).toBeGreaterThan(0.8 * (bottom - top - 4.5));
    document.createElement = was;
  });

  it('is never much longer for a high rank', () => {
    for (const r of [8, 10, 13]) for (const rank of [1, 2, 3, 4, 5, 6]) {
      const { top, bottom } = standardBox(r, rank), long = bottom - top;
      expect(long).toBeGreaterThan(standardBox(r, rank - 1).bottom - standardBox(r, rank - 1).top);
      expect(long).toBeLessThan(4.1 * r);
    }
  });
});
