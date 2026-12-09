import { describe, expect, it, vi } from 'vitest';
import { EMBARKED_SWELL_MS, drawWaterGlints, embarkedSwellOffset, idleBoxes, type IdleView } from './idleLife';
import type { PlayerView } from '../types';

function riverOnlyView(): PlayerView {
  const width = 4;
  const height = 4;
  const tiles = Array.from({ length: width * height }, (_, i) => ({
    explored: true,
    visible: true,
    terrain: 'Grassland',
    // Put a river edge on a central tile so buildRiverNetwork yields curves.
    river: i === 5 ? 1 : 0,
  }));
  return { width, height, tiles } as unknown as PlayerView;
}

const idleView = (far = false): IdleView => ({
  toScreen: (p) => ({ x: p.x + 200, y: p.y + 200 }),
  hexPx: 40,
  far,
  w: 800,
  h: 600,
  dpr: 1,
});

describe('idleLife river glints', () => {
  it('treats visible rivers as idle-life candidates even with no Ocean/Coast tiles', () => {
    const view = riverOnlyView();
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      setTransform: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      quadraticCurveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      strokeStyle: '',
      lineCap: '',
      lineWidth: 1,
      globalAlpha: 1,
    } as unknown as CanvasRenderingContext2D;

    const candidates = drawWaterGlints(ctx, view, 0, idleView(false));
    expect(candidates).toBeGreaterThan(0);
    expect(drawWaterGlints(ctx, view, 0, idleView(true))).toBe(0);
    expect(idleBoxes(view, 0, idleView(true))).toEqual([]);
  });

  it('computes gentle bounded swell for embarked units and holds at 0 when still or far', () => {
    expect(embarkedSwellOffset(1, 500, 40, true)).toBe(0);
    expect(embarkedSwellOffset(1, 500, 10, false)).toBe(0);
    const a = embarkedSwellOffset(0, EMBARKED_SWELL_MS / 4, 40, false);
    const b = embarkedSwellOffset(0, (EMBARKED_SWELL_MS * 3) / 4, 40, false);
    expect(a).toBeGreaterThan(0);
    expect(a).toBeLessThanOrEqual(1.1);
    expect(b).toBeCloseTo(-a);
  });
});
