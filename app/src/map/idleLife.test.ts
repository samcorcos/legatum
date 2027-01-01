// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { draw, type RenderInput } from './render';
import { NORMAL } from './stance';
import { tableStandIn } from './tableStandIn';
import { Board } from './view';
import type { PlayerView } from '../types';

describe('idle water', () => {
  it('keeps the clock for visible water in 3D, and sleeps on dry, still or far views and on the flat map', () => {
    const width = 4;
    const height = 4;
    const tiles = Array.from({ length: width * height }, (_, i) => ({
      explored: true,
      visible: true,
      terrain: i === 5 ? 'Grassland' : i === 6 ? 'Coast' : 'Ocean',
      river: i === 5 ? 1 : 0,
      owner: null,
      resource: null,
      improvement: null,
      road: 0,
      ruin: false,
      wonder: null,
    }));
    const view = {
      me: 0,
      turn: 1,
      team: 0,
      width,
      height,
      tiles,
      cities: [],
      units: [],
      players: [{ id: 0, faction: 'Rome', team: 0, era: 1, alive: true }],
      diplomacy: { relations: [], actions: [] },
      barbarian_camps: [],
      aircraft: [],
      finished: false,
    } as unknown as PlayerView;
    const makeCtx = () => {
      const target: Record<string, unknown> = {
        canvas: { width: 800, height: 600 },
        measureText: () => ({ width: 20 }),
        createRadialGradient: () => ({ addColorStop() {} }),
        createLinearGradient: () => ({ addColorStop() {} }),
        createPattern: () => ({ setTransform() {} }),
        getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
        createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
        getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
      };
      const ctx = new Proxy(target, {
        get(o, k) { return k in o ? o[k as string] : () => {}; },
        set(o, k, v) { o[k as string] = v; return true; },
      }) as unknown as CanvasRenderingContext2D;
      return { ctx };
    };
    const offscreen = makeCtx().ctx;
    const OrigOffscreenCanvas = globalThis.OffscreenCanvas;
    const OrigPath2D = globalThis.Path2D;
    vi.stubGlobal('OffscreenCanvas', undefined);
    vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} ellipse() {} rect() {} addPath() {} });
    const getContextSpy = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(offscreen);
    try {

    const dryView = {
      ...view,
      tiles: tiles.map((t) => ({ ...t, terrain: 'Grassland', river: 0 })),
    } as unknown as PlayerView;
    const riverOnly3d = {
      ...view,
      tiles: tiles.map((t, i) => ({ ...t, terrain: 'Grassland', river: i === 5 ? 1 : 0 })),
    } as unknown as PlayerView;

    const baseCam = { x: 80, y: 60, zoom: 1 };
    const tableCam = { ...baseCam, table: { ...NORMAL, board: new Board(tableStandIn(width, height, 0)) } };
    const makeInput = (cam: RenderInput['cam'], time: number, overrides: Partial<RenderInput> = {}): RenderInput => ({
      view,
      cam,
      width: 800,
      height: 600,
      dpr: 1,
      time,
      idle: true,
      hover: null,
      selectedUnit: null,
      selectedCity: null,
      path: null,
      pathAttack: false,
      pathUnreachable: null,
      pendingLines: [],
      pendingMarks: new Map(),
      rangedTiles: null,
      unitPos: new Map(),
      seatColor: '#9a3322',
      reducedMotion: false,
      ...overrides,
    });

    const { ctx } = makeCtx();
    expect(draw(ctx, makeInput(tableCam, 0)).idle).toBe(true);
    expect(draw(ctx, makeInput(tableCam, 0, { view: riverOnly3d })).idle).toBe(true);
    expect(draw(ctx, makeInput(tableCam, 0, { view: dryView })).idle).toBe(false);
    expect(draw(ctx, makeInput(tableCam, 0, { idle: false, reducedMotion: true })).idle).toBe(false);
    expect(draw(ctx, makeInput({ ...tableCam, zoom: 0.4 }, 0)).idle).toBe(false);
    expect(draw(ctx, makeInput(baseCam, 0)).idle).toBe(false);
    } finally {
      getContextSpy.mockRestore();
      vi.stubGlobal('OffscreenCanvas', OrigOffscreenCanvas);
      vi.stubGlobal('Path2D', OrigPath2D);
    }
  });
});
