import { describe, expect, it, vi } from 'vitest';
import { TerrainCache } from './terrain';

describe('TerrainCache.stampTowns HiDPI transform', () => {
  it('applies CSS-pixel dpr scaling before translating and scaling towns (regression #484)', () => {
    const ops: string[] = [];
    const g = {
      save: vi.fn(() => ops.push('save')),
      restore: vi.fn(() => ops.push('restore')),
      setTransform: vi.fn((a: number, b: number, c: number, d: number, e: number, f: number) =>
        ops.push(`setTransform(${a},${b},${c},${d},${e},${f})`),
      ),
      translate: vi.fn((x: number, y: number) => ops.push(`translate(${Math.round(x)},${Math.round(y)})`)),
      scale: vi.fn((x: number, y: number) => ops.push(`scale(${x},${y})`)),
    } as unknown as CanvasRenderingContext2D;

    const fakeCache = {
      w: 10,
      tiles: [{ explored: true, visible: true }],
      cityAt: new Map([[0, { id: 1, owner: 0, population: 3 }]]),
      hold: { towns: new Set<number>() },
      drawTown: vi.fn(() => ops.push('drawTown')),
    };

    TerrainCache.prototype.stampTowns.call(
      fakeCache as unknown as TerrainCache,
      g,
      { x: 0, y: 0, zoom: 1.5 },
      1000,
      600,
      2,
      (tile) => tile === 0,
    );

    expect(ops[0]).toBe('save');
    expect(ops[1]).toBe('setTransform(2,0,0,2,0,0)');
    expect(ops).toContain('drawTown');
    expect(ops[ops.length - 1]).toBe('restore');
    expect(ops.filter((o) => o === 'save').length).toBe(ops.filter((o) => o === 'restore').length);
  });
});
