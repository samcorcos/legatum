import { describe, expect, it, vi } from 'vitest';
import { CITY_GROUND, cityDrawDrop, cityDrawScale, cityPlacement } from './cityArt';
import { worldOf } from './momentFx';
import { wallGlintBox } from './momentFxDraw';
import { CITY_WORLD, LEVELS, TerrainCache } from './terrain';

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
      chunks: new Map(), under: [],
      townIsMark: (TerrainCache.prototype as unknown as { townIsMark: unknown }).townIsMark,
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

describe('the cut-out of a town follows the land under it (#2322)', () => {
  const STANDIN = LEVELS.length, near = 3, far = 2;
  /** The town at 0,0 stamped at 0.85x (its painting), over the chunks given. */
  const asMark = (levels: { level: number; stale?: boolean }[], under: number[]) => {
    const paint = vi.fn();
    const cache = Object.assign(Object.create(TerrainCache.prototype), {
      w: 1, h: 1, dpr: 1, curLevel: near, under, hold: { towns: new Set() }, cityAt: new Map([[0, { id: 1 }]]), tiles: [{ explored: true, visible: true }], drawTown: paint,
      chunks: new Map(levels.map(({ level, stale = false }) => [`${level}:0:0`, { level, stale }])),
    }) as TerrainCache;
    const g = { save() {}, restore() {}, translate() {}, scale() {}, setTransform() {} } as unknown as CanvasRenderingContext2D;
    cache.stampTowns(g, { x: 0, y: 0, zoom: LEVELS[near] }, 1000, 600, 1, () => true);
    return paint.mock.calls[0]![4];
  };

  it('is the far mark while a zoomed-out level stands in, and the painted town once the land is sharp', () => {
    expect(asMark([{ level: STANDIN }, { level: far }], [STANDIN, far])).toBe(true);
    expect(asMark([{ level: STANDIN }, { level: far }, { level: near }], [])).toBe(false);
  });

  it('is the painted town over the whole-map stand-in, and past a level left from an earlier turn', () => {
    expect(asMark([{ level: STANDIN }], [STANDIN])).toBe(false);
    expect(asMark([{ level: STANDIN, stale: true }, { level: far, stale: true }], [STANDIN, far])).toBe(false);
    expect(asMark([], [])).toBe(false);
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
      unmet: new Set(), ownerEra: new Map(),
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

  it('invalidates a neighboring chunk at the 0.85 cache level when revealing an East Coast shifts a walled Metropolis westward across the chunk edge', () => {
    const w = 14, h = 4;
    const westChunk = { level: 3, cx: 0, cy: 0, stale: false, canvas: null, used: 0 };
    const eastChunk = { level: 3, cx: 1, cy: 0, stale: false, canvas: null, used: 0 };
    const chunks = new Map([
      ['3:0:0', westChunk],
      ['3:1:0', eastChunk],
    ]);
    const cache = {
      w,
      h,
      organic: false,
      tiles: [] as unknown[],
      cityAt: new Map(),
      wallAt: new Map(),
      unmet: new Set(), ownerEra: new Map(),
      sig: new Int32Array(w * h),
      hold: { towns: new Set<number>(), walls: new Set<number>(), pop: new Map(), era: new Map(), owner: new Map(), sig: '' },
      chunks,
      cancelJob: vi.fn(),
      rebuildRelief: vi.fn(),
      rebuildFields: vi.fn(),
      staleNear: (TerrainCache.prototype as unknown as { staleNear: (r: [number, number, number, number][]) => void }).staleNear,
    };
    const makeMapView = (eastExplored: boolean) => {
      const tiles = Array.from({ length: w * h }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: 0 }));
      // City at (q=10, r=1) sits at wx=654.71, east of the lv=3 (0.85) chunk boundary at wx=602.35.
      // Its East neighbor (q=11, r=1) sits at wx=717.07 (114.7 world px east of 602.35), strictly outside
      // a single-tile staleNear margin (HEX_SIZE * 2.4 = 86.4) from chunk 3:0,0.
      tiles[1 * w + 11] = { explored: eastExplored, visible: eastExplored, terrain: eastExplored ? 'Coast' : 'Grassland', owner: 0 };
      return {
        width: w,
        height: h,
        me: 0,
        players: [{ id: 0, faction: 'Byzantium', era: 2 }],
        tiles,
        cities: [{ id: 1, owner: 0, pos: { q: 10, r: 1 }, population: 14, visible: true, walls: true, walls_level: 3 }],
      };
    };

    const cacheView = cache as unknown as TerrainCache;
    TerrainCache.prototype.update.call(cacheView, makeMapView(false) as never);
    westChunk.stale = false;
    eastChunk.stale = false;

    // Revealing the East Coast tile shifts the walled Metropolis westward into chunk 3:0,0; both chunks must invalidate.
    TerrainCache.prototype.update.call(cacheView, makeMapView(true) as never);
    expect(eastChunk.stale).toBe(true);
    expect(westChunk.stale).toBe(true);
  });

  it('aligns wallGlintBox with the shared shifted cityPlacement box', () => {
    const baseScale = cityDrawScale('medieval-metropolis');
    const placement = cityPlacement(baseScale, true, [0], CITY_WORLD);
    expect(placement.dx).toBeLessThan(0);

    const at = { q: 10, r: 1 };
    const zoom = 1.5;
    const box = wallGlintBox(
      at,
      { population: 14, owner: 0, ring: 'medieval-walls-metropolis', placement },
      1,
      { toScreen: (p) => ({ x: p.x * zoom, y: p.y * zoom }), zoom, eraOf: () => 2 },
    );

    const w = worldOf(at);
    const drawSize = CITY_WORLD * placement.ringScale * zoom;
    const groundCenter = (CITY_GROUND.x0 + CITY_GROUND.x1) / 2;
    expect(box.s).toBeCloseTo(drawSize, 5);
    expect(box.x).toBeCloseTo((w.x + placement.dx) * zoom - (groundCenter / 512) * drawSize, 5);
    expect(box.y).toBeCloseTo((w.y + placement.dy + cityDrawDrop()) * zoom - (CITY_GROUND.middle / 512) * drawSize, 5);
  });
});
