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

describe('TerrainCache wall ring selection and cache invalidation', () => {
  const makeCache = () => {
    const staleNear = vi.fn();
    const cache = {
      w: 2,
      h: 2,
      organic: false,
      tiles: [] as unknown[],
      cityAt: new Map(),
      wallAt: new Map(),
      ownerEra: new Map(),
      sig: new Int32Array(4),
      hold: { towns: new Set<number>(), walls: new Set<number>(), pop: new Map(), era: new Map(), owner: new Map(), sig: '' },
      cancelJob: vi.fn(),
      rebuildRelief: vi.fn(),
      rebuildFields: vi.fn(),
      staleNear,
    };
    return { cache, staleNear };
  };

  const makeView = (cities: unknown[]) => ({
    width: 2,
    height: 2,
    me: 0,
    players: [{ id: 0, faction: 'Byzantium', era: 3 }],
    tiles: Array.from({ length: 4 }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: 0 })),
    cities,
  });

  it('selects constantinople-walls, holds footings during construction animation, and repaints when switching at an unchanged wall level', () => {
    const { cache, staleNear } = makeCache();
    const generic = makeView([{ id: 1, owner: 0, pos: { q: 0, r: 0 }, population: 6, visible: true, walls: true, walls_level: 3 }]);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, generic as never);
    expect(TerrainCache.prototype.ringStem.call(cache as unknown as TerrainCache, 0)).toBe('medieval-walls-town');
    expect(staleNear).toHaveBeenCalledTimes(1);

    // Same walls_level (3), now marked as Walls of Constantinople: must dirty the cache and switch ring stem.
    const constantinople = makeView([{ id: 1, owner: 0, pos: { q: 0, r: 0 }, population: 6, visible: true, walls: true, walls_level: 3, constantinople_walls: true }]);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, constantinople as never);
    expect(staleNear).toHaveBeenCalledTimes(2);
    expect(TerrainCache.prototype.ringStem.call(cache as unknown as TerrainCache, 0)).toBe('constantinople-walls');

    // Construction animation hold keeps the footings ring until the finishing moment releases it.
    cache.hold.walls.add(0);
    expect(TerrainCache.prototype.ringStem.call(cache as unknown as TerrainCache, 0)).toBe('constantinople-walls-footings');
    cache.hold.walls.delete(0);
    expect(TerrainCache.prototype.ringStem.call(cache as unknown as TerrainCache, 0)).toBe('constantinople-walls');
  });

  it('switches Medieval rings as population grows and uses the held size during growth', () => {
    const { cache, staleNear } = makeCache();
    const cacheView = cache as unknown as TerrainCache;
    const ring = () => TerrainCache.prototype.ringStem.call(cacheView, 0);
    const city = { id: 1, owner: 0, pos: { q: 0, r: 0 }, visible: true, walls: true, walls_level: 3 };
    for (const [population, expected] of [[3, 'medieval-walls'], [4, 'medieval-walls-town'], [8, 'medieval-walls-city'], [13, 'medieval-walls-metropolis']] as const) {
      TerrainCache.prototype.update.call(cacheView, makeView([{ ...city, population }]) as never);
      expect(ring()).toBe(expected);
    }
    expect(staleNear).toHaveBeenCalledTimes(4);
    cache.hold.pop.set(0, 12);
    expect(ring()).toBe('medieval-walls-city');
  });

  it('selects constantinople-walls-footings while WallsOfConstantinople is under construction (own production and public rival stage)', () => {
    const { cache } = makeCache();
    const building = makeView([
      { id: 1, owner: 0, pos: { q: 0, r: 0 }, population: 5, visible: true, walls: false, detail: { producing: { kind: 'Building', building: 'WallsOfConstantinople' }, production_stored: 10, production_cost: 100 } },
      { id: 2, owner: 0, pos: { q: 1, r: 0 }, population: 5, visible: true, walls: false, constantinople_walls_stage: 1 },
    ]);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, building as never);
    expect(TerrainCache.prototype.ringStem.call(cache as unknown as TerrainCache, 0)).toBe('constantinople-walls-footings');
    expect(TerrainCache.prototype.ringStem.call(cache as unknown as TerrainCache, 1)).toBe('constantinople-walls-footings');
  });
});
