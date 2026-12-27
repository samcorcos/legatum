// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { EMBARKED_SWELL_MS, drawWaterGlints, embarkedSwellOffset, hasIdleWater, idleBoxes, type IdleView } from './idleLife';
import { draw, idleClipBoxes, type RenderInput } from './render';
import { NORMAL } from './stance';
import { tableStandIn } from './tableStandIn';
import { Board } from './view';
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
    expect(hasIdleWater(view, idleView(false))).toBe(true);
    expect(hasIdleWater(view, idleView(true))).toBe(false);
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

  it('skips 2D sea and river glint strokes and idle clip boxes in 3D while keeping visible water on the idle clock, and sleeps on dry or still 3D views', () => {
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
    const embarkedView = {
      ...view,
      units: [{ id: 1, owner: 0, kind: 'Spearman', pos: { q: 2, r: 1 }, hp: 100, military: true, moves: 2, max_moves: 2, strength: 20, ranged: 0, range: 0, fortify: 0, level: 0 }],
    } as unknown as PlayerView;

    const makeCtx = () => {
      const glintStrokes: string[] = [];
      let strokeStyle = '';
      const target: Record<string, unknown> = {
        canvas: { width: 800, height: 600 },
        get strokeStyle() { return strokeStyle; },
        set strokeStyle(v: string) { strokeStyle = v; },
        stroke: () => { if (strokeStyle === '#fbf6ea') glintStrokes.push(strokeStyle); },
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
      return { ctx, glintStrokes };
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
      idleT: time,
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

    // Across a full glint period, 3D with visible water draws zero #fbf6ea strokes and zero 2D clip boxes,
    // while still reporting idle=true so the shared IDLE_FPS clock advances the 3D water shader.
    const ctx3d = makeCtx();
    let boxes3d = 0;
    for (let t = 0; t < 5200; t += 200) {
      const res = draw(ctx3d.ctx, makeInput(tableCam, t));
      expect(res.idle).toBe(true);
      boxes3d += idleClipBoxes(embarkedView, tableCam, 800, 600, t).length;
    }
    expect(ctx3d.glintStrokes).toHaveLength(0);
    expect(boxes3d).toBe(0);

    // Visible rivers alone also keep 3D water ticking without drawing 2D glint strokes.
    const ctxRiver3d = makeCtx();
    expect(draw(ctxRiver3d.ctx, makeInput(tableCam, 0, { view: riverOnly3d })).idle).toBe(true);
    expect(ctxRiver3d.glintStrokes).toHaveLength(0);

    // Dry 3D land, animations off (idle=false), and far zoom all report idle=false so 3D sleeps.
    const ctxDry3d = makeCtx();
    expect(draw(ctxDry3d.ctx, makeInput(tableCam, 0, { view: dryView })).idle).toBe(false);
    expect(draw(ctxDry3d.ctx, makeInput(tableCam, 0, { idle: false, reducedMotion: true })).idle).toBe(false);
    expect(draw(ctxDry3d.ctx, makeInput({ ...tableCam, zoom: 0.4 }, 0)).idle).toBe(false);
    expect(ctxDry3d.glintStrokes).toHaveLength(0);

    // 2D keeps both water/river strokes and idle clip boxes (including for the embarked unit on Coast).
    const ctx2d = makeCtx();
    let boxes2d = 0;
    for (let t = 0; t < 5200; t += 200) {
      const res = draw(ctx2d.ctx, makeInput(baseCam, t));
      expect(res.idle).toBe(true);
      boxes2d += idleClipBoxes(embarkedView, baseCam, 800, 600, t).length;
    }
    expect(ctx2d.glintStrokes.length).toBeGreaterThan(0);
    expect(boxes2d).toBeGreaterThan(0);
    } finally {
      getContextSpy.mockRestore();
      vi.stubGlobal('OffscreenCanvas', OrigOffscreenCanvas);
      vi.stubGlobal('Path2D', OrigPath2D);
    }
  });
});
