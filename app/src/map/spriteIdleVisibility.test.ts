// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { UnitView } from '../types';
import { hexToPixel } from '../hex';
import { HEX_SIZE, tokenHalf } from './grid';
import { draw, type RenderInput } from './render';
import { animatedFigureRect, miniatureGeometry } from './sprites';
import { unitAnimMeta } from '../unitAnim';

it('fits wide painterly figures without shifting their footing or shrinking the upright Spearman', () => {
  const w = 18;
  const { S, baseDy } = miniatureGeometry(w);
  const x = 120, y = 140;
  const tank = unitAnimMeta('MainBattleTank', 'India', 'painterly')!;
  const infantry = unitAnimMeta('Infantry', undefined, 'painterly', true)!;
  for (const meta of [tank, infantry]) {
    const rect = animatedFigureRect(meta, x, y, w);
    expect(rect.w * meta.figureWidthFrac!).toBeCloseTo(S);
    expect(rect.x + rect.w * meta.pivot[0] / meta.cell[0]).toBeCloseTo(x);
    expect(rect.y + rect.h * meta.pivot[1] / meta.cell[1]).toBeCloseTo(y + baseDy);
  }
  const spear = unitAnimMeta('Spearman', 'India', 'painterly')!;
  const rect = animatedFigureRect(spear, x, y, w);
  expect(rect.h * spear.figureHeightFrac!).toBeCloseTo(S * 0.88);
});

it('applies displayScale inside the width cap around the ground pivot for the pilot lineup (#1475)', () => {
  const w = 18;
  const { S, baseDy } = miniatureGeometry(w);
  const x = 120, y = 140;
  const spear = unitAnimMeta('Spearman', 'India', 'painterly')!;
  const settler = unitAnimMeta('Settler', 'India', 'painterly')!;
  const cuirassier = unitAnimMeta('Cuirassier', 'India', 'painterly')!;
  const howitzer = unitAnimMeta('Howitzer', 'India', 'painterly')!;
  const landship = unitAnimMeta('EarlyTank', 'India', 'painterly')!;
  const scout = unitAnimMeta('Scout', 'India', 'painterly')!;
  const barbSpear = unitAnimMeta('Spearman', undefined, 'painterly', true)!;
  const barbScout = unitAnimMeta('Scout', undefined, 'painterly', true)!;

  for (const meta of [spear, settler, cuirassier, howitzer, landship, scout, barbSpear, barbScout]) {
    const r = animatedFigureRect(meta, x, y, w);
    expect(r.x + r.w * meta.pivot[0] / meta.cell[0]).toBeCloseTo(x);
    expect(r.y + r.h * meta.pivot[1] / meta.cell[1]).toBeCloseTo(y + baseDy);
    expect(r.w * meta.figureWidthFrac!).toBeLessThanOrEqual(S + 1e-6);
  }

  const visH = (m: typeof spear) => animatedFigureRect(m, x, y, w).h * m.figureHeightFrac!;
  // Settler has no tall spear above her head, so her overall height sits below Spearman's spear-tip height.
  expect(visH(settler)).toBeLessThan(visH(spear) * 0.82);
  // Cuirassier (tightened silhouette without detached idle/move smoke) renders at full cavalry height inside the width cap.
  expect(visH(cuirassier)).toBeCloseTo(S * 0.88);
  // Howitzer sits in proportion with Landship rather than towering over it.
  expect(visH(howitzer)).toBeLessThan(visH(landship) * 1.2);
});

function mockCtx(): CanvasRenderingContext2D {
  const grad = { addColorStop: () => {} };
  return new Proxy({
    canvas: { width: 800, height: 600 },
    measureText: (t: string) => ({ width: t.length * 7 }),
    createLinearGradient: () => grad,
    createRadialGradient: () => grad,
    getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
    createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
    getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
  } as unknown as CanvasRenderingContext2D, {
    get(target, prop) {
      if (prop in target) return (target as unknown as Record<PropertyKey, unknown>)[prop];
      return () => {};
    },
    set(target, prop, value) {
      (target as unknown as Record<PropertyKey, unknown>)[prop] = value;
      return true;
    },
  });
}

function minimalView(unit: UnitView): RenderInput['view'] {
  const width = 4;
  const height = 4;
  const tiles = Array.from({ length: width * height }, (_, i) => ({
    pos: { q: i % width, r: Math.floor(i / width) },
    terrain: 'Plains' as const,
    feature: 'None' as const,
    resource: null,
    natural_wonder: null,
    improvement: null,
    road: false,
    owner: null,
    visibility: 'Visible' as const,
    camp: false,
    ruin: false,
    worked: false,
    pillaged: false,
    river_edges: 0,
  }));
  return {
    turn: 1,
    me: 0,
    width,
    height,
    tiles,
    units: [unit],
    cities: [],
    players: [{
      id: 0, name: 'You', faction: 'Rome', alive: true, era: 'Ancient',
      score: 0, vp: 0, gold: 0, gold_per_turn: 0, science_per_turn: 0,
      research: null, techs: [], met: [], at_war: [], alliances: [],
      trade_routes: 0, cities: 0, pop: 0, military: 20, wonders: [],
    }],
    air_units: [],
    constructions: [],
    wonder_owners: {},
    great_works: [],
    map_labels: [],
    deals: [],
    pending_offers: [],
    barbarian_neutral: false,
    victory_points: 0,
    victory_target: 10,
    finished: false,
    winner: null,
  } as unknown as RenderInput['view'];
}

function makeInput(view: RenderInput['view'], cam: { x: number; y: number; zoom: number }, width = 800, height = 600): RenderInput {
  return {
    view,
    cam,
    width,
    height,
    dpr: 1,
    time: 1000,
    pulseTime: 1000,
    hover: null,
    lens: 'default',
    lensTiles: undefined,
    overlays: undefined,
    selectedUnit: null,
    selectedCity: null,
    path: null,
    pathAttack: false,
    pathUnreachable: null,
    pendingLines: [],
    pendingMarks: new Map(),
    seatColor: '#8b2d2d',
    cues: [],
    pings: [],
    rangedTiles: null,
    reachFrom: null,
    territory: null,
    improve: null,
    place: null,
    unitPos: new Map(),
    spriteMode: 'painterly',
    spriteIdle: true,
    idle: true,
    idleT: 1000,
    reducedMotion: false,
  };
}

describe('draw() spriteIdle visibility bounds', () => {
  const OrigImage = globalThis.Image;
  const OrigPath2D = globalThis.Path2D;
  const OrigOffscreenCanvas = globalThis.OffscreenCanvas;

  beforeEach(() => {
    // Stub HTMLImageElement so sheet images finish loading synchronously on src assignment.
    class SyncImage {
      complete = false;
      naturalWidth = 0;
      naturalHeight = 0;
      onload: (() => void) | null = null;
      private _src = '';
      get src() { return this._src; }
      set src(v: string) {
        this._src = v;
        this.complete = true;
        this.naturalWidth = 1024;
        this.naturalHeight = 256;
        this.onload?.();
      }
    }
    class StubPath2D {
      moveTo() {}
      lineTo() {}
      closePath() {}
      arc() {}
      ellipse() {}
      rect() {}
      addPath() {}
    }
    vi.stubGlobal('Image', SyncImage);
    vi.stubGlobal('Path2D', StubPath2D);
    // The test DOM's OffscreenCanvas has no 2D context: hide it so map canvases are plain
    // <canvas> elements, then stub canvas.getContext so they draw into a mock.
    vi.stubGlobal('OffscreenCanvas', undefined);
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => mockCtx());
  });

  afterEach(() => {
    vi.stubGlobal('Image', OrigImage);
    vi.stubGlobal('Path2D', OrigPath2D);
    vi.stubGlobal('OffscreenCanvas', OrigOffscreenCanvas);
    vi.restoreAllMocks();
  });

  it('keeps spriteIdle false for an offscreen unit inside the +-60px coarse margin, and true once its figure rect crosses into view', () => {
    const unit: UnitView = {
      id: 1, owner: 0, kind: 'Spearman', pos: { q: 1, r: 1 },
      hp: 100, moves: 2, max_moves: 2, military: true, fortify: 0,
    } as unknown as UnitView;
    const view = minimalView(unit);
    const wp = hexToPixel(unit.pos, HEX_SIZE);
    const width = 800;
    const height = 600;
    const zoom = 1;
    const ctx = mockCtx();

    // Prime the spearman idle sheet load (first draw initiates async Image load, second draw resolves the frame).
    const centerCam = { x: wp.x, y: wp.y, zoom };
    draw(ctx, makeInput(view, centerCam, width, height));
    const centered = draw(ctx, makeInput(view, centerCam, width, height));
    expect(centered.spriteIdle).toBe(true);

    // Place the Spearman's anchor at x = -55 (inside the +-60px coarse cull, but its idle figure rect is completely offscreen).
    const offscreenCam = { x: wp.x + width / 2 + 55, y: wp.y, zoom };
    const meta = unitAnimMeta('Spearman', 'Rome', 'painterly')!;
    const tw = tokenHalf(HEX_SIZE * zoom);
    const offRect = animatedFigureRect(meta, -55, height / 2, tw);
    expect(offRect.x + offRect.w).toBeLessThanOrEqual(0);
    const offscreen = draw(ctx, makeInput(view, offscreenCam, width, height));
    expect(offscreen.spriteIdle).toBe(false);

    // Pan slightly right so the Spearman's idle figure rect crosses into the viewport (anchor at x = -15).
    const crossingCam = { x: wp.x + width / 2 + 15, y: wp.y, zoom };
    const crossRect = animatedFigureRect(meta, -15, height / 2, tw);
    expect(crossRect.x + crossRect.w).toBeGreaterThan(0);
    const crossing = draw(ctx, makeInput(view, crossingCam, width, height));
    expect(crossing.spriteIdle).toBe(true);

    // Far zoom draws unit pips instead of animated sprites, so spriteIdle stays false even when centered.
    const farZoom = draw(ctx, makeInput(view, { x: wp.x, y: wp.y, zoom: 0.25 }, width, height));
    expect(farZoom.spriteIdle).toBe(false);
  });
});
