// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { hexToPixel } from '../hex';
import type { CityView, PlayerView, TileView, UnitView } from '../types';
import { HEX_SIZE, sealRadius, tokenHalf } from './grid';
import { holdAt, worldOf, type MomentPlan } from './momentFx';
import { drawMomentFx, drawMomentGround, type MomentView } from './momentFxDraw';
import { draw, type RenderInput } from './render';
import { badgeRadius, pieceHeight, pieceSpot } from './tableMarks';
import { standardBox } from './unitStandard';
import { tableStandIn } from './tableStandIn';
import { Board, worldToScreen, type Camera } from './view';

type Pt = { x: number; y: number };
const flat = (p: Pt) => ({ x: 3 * p.x - 40, y: 3 * p.y + 25 });
/** Leaned and turned: a map unit north and one east are neither upright nor equally long on screen, and height goes up. */
const leaned = (p: Pt, rise = 0) => ({ x: 2.6 * p.x - 1.5 * p.y + 90, y: p.x + 1.8 * p.y - 2 * rise - 30 });

/** The outline of whatever is filled for these moments, in screen space. */
function drawn(plan: Partial<MomentPlan>, t: number, table: boolean, reach?: number): Pt[] {
  const at: Pt[] = [], put = (x: number, y: number) => at.push({ x, y });
  const ctx = new Proxy({ moveTo: put, lineTo: put, createLinearGradient: () => ({ addColorStop() {} }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
  const view = { toScreen: table ? leaned : flat, table, hexPx: 3 * HEX_SIZE, zoom: 3, dpr: 1, colorOf: () => '#345', city: () => ({ population: 5, owner: 0, ring: 'medieval-walls', reach }) };
  drawMomentGround(ctx as unknown as CanvasRenderingContext2D, { tiles: [], walls: [], ...plan } as unknown as MomentPlan, t, view as unknown as MomentView);
  return at;
}

it.each([true, false])('fills just the hex that changes hands, on the table: %s', (table) => {
  const hex = { q: 4, r: 3 }, c = worldOf(hex), to = table ? leaned : flat;
  const at = drawn({ tiles: [{ tile: 0, hex, from: null, to: 1, t: 1000, origin: { q: 5, r: 3 }, seed: 1 }] }, 1200, table);
  expect(at).toHaveLength(6);
  at.forEach((p, i) => {
    const a = Math.PI * (2 * i - 1) / 6, corner = to({ x: c.x + Math.cos(a) * HEX_SIZE, y: c.y + Math.sin(a) * HEX_SIZE });
    expect(p.x).toBeCloseTo(corner.x, 6); expect(p.y).toBeCloseTo(corner.y, 6);
  });
});

it.each([[undefined, 20.2], [29, 21.46], [60, 44.4]])('runs the light of new Walls round the solid ring, from its foot to its top, in a town that goes %s far', (reach, ring) => {
  const hex = { q: 4, r: 3 }, c = worldOf(hex);
  const at = drawn({ walls: [{ city: 1, at: hex, fromHp: 0, toHp: 50, tile: 0, t: 1000 }] }, 1750, true, reach);
  expect(at).toHaveLength(144);
  for (const p of at) {
    // Undone for each height: somewhere between the foot and the top, the point lies on the ring.
    const off = [0, 2.2].map((rise) => { const x = p.x - 90, y = p.y + 30 + 2 * rise, d = 2.6 * 1.8 + 1.5; return Math.hypot((1.8 * x + 1.5 * y) / d - c.x, (2.6 * y - x) / d - c.y) - ring; });
    expect(Math.min(...off.map(Math.abs), off[0]! * off[1]! < 0 ? 0 : 9)).toBeLessThan(0.9);
  }
});

it('clips a promotion glint on the 3D badge when unitGlint is provided, and keeps 2D ground-counter geometry otherwise', () => {
  const emptyPlan = { total: 3000, shown: Infinity, founds: [], builds: [], tiles: [], flips: [], grows: [], roads: [], improves: [], reveals: [], seals: [], walls: [], capitals: [], glints: [{ unit: 7, t: 1000, seed: 1 }] } satisfies MomentPlan;
  const run = (unitGlint?: MomentView['unitGlint']) => {
    const arcs: [number, number, number][] = [];
    const ctx = new Proxy(
      { arc: (x: number, y: number, r: number) => { arcs.push([x, y, r]); } },
      { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true },
    );
    const view: MomentView = {
      toScreen: flat, table: !!unitGlint, hexPx: 45, zoom: 1, dpr: 1, far: false, w: 800, h: 600,
      colorOf: () => '#345', eraOf: () => 0, factionOf: () => undefined,
      unitAt: () => ({ x: 100, y: 200 }), tokenHalf: 24, landmarkAt: () => null, city: () => null,
      ...(unitGlint ? { unitGlint } : {}),
    };
    drawMomentFx(ctx as unknown as CanvasRenderingContext2D, emptyPlan, 1450, view);
    return arcs;
  };
  expect(run(() => ({ at: { x: 412, y: 188 }, r: 14, trace: (g) => g.arc(1, 2, 3, 0, 1) }))).toEqual([[1, 2, 3]]);
  expect(run(undefined)).toEqual([[flat({ x: 100, y: 200 }).x, flat({ x: 100, y: 200 }).y, 24 * 1.15]]);
});

it('draw() sweeps a promotion glint over the 3D badge (posed and far-city), leaving 2D unchanged', () => {
  const origOffscreen = globalThis.OffscreenCanvas;
  const origPath2D = globalThis.Path2D;
  const origGetContext = HTMLCanvasElement.prototype.getContext;
  const makeStubCtx = () => {
    const arcs: { x: number; y: number; r: number }[] = [];
    const fills: { style: unknown; clipArc: { x: number; y: number; r: number } | null }[] = [];
    let points: [number, number][] = [];
    let lastArc: { x: number; y: number; r: number } | null = null;
    let clippedArc: { x: number; y: number; r: number } | null = null;
    const state: Record<string, unknown> = { fillStyle: '', strokeStyle: '', globalAlpha: 1, lineWidth: 1 };
    const ctx = new Proxy({
      canvas: { width: 1000, height: 600 },
      arc: (x: number, y: number, r: number) => { lastArc = { x, y, r }; arcs.push(lastArc); },
      beginPath: () => { points = []; },
      moveTo: (x: number, y: number) => { points.push([x, y]); },
      lineTo: (x: number, y: number) => { points.push([x, y]); },
      // A badge's cloth is clipped by its corners: its middle, and half its height.
      clip: () => {
        const ys = points.map((p) => p[1]), top = Math.min(...ys), bottom = Math.max(...ys);
        clippedArc = points.length ? { x: points[0]![0] / 2 + points[1]![0] / 2, y: (top + bottom) / 2, r: (bottom - top) / 2 } : lastArc;
      },
      fill: () => { fills.push({ style: state.fillStyle, clipArc: clippedArc }); },
      restore: () => { clippedArc = null; },
      measureText: () => ({ width: 20 }),
      createLinearGradient: () => ({ addColorStop() {} }),
      createRadialGradient: () => ({ addColorStop() {} }),
      createPattern: () => ({ setTransform() {} }),
      getImageData: () => ({ data: new Uint8ClampedArray(16) }),
      createImageData: () => ({ data: new Uint8ClampedArray(16) }),
    }, {
      get: (o, k) => (k in o ? (o as Record<PropertyKey, unknown>)[k] : k in state ? state[k as string] : () => {}),
      set: (_, k, v) => { state[k as string] = v; return true; },
    });
    return { ctx: ctx as unknown as CanvasRenderingContext2D, fills };
  };
  try {
    vi.stubGlobal('OffscreenCanvas', undefined);
    vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} });
    HTMLCanvasElement.prototype.getContext = (() => makeStubCtx().ctx) as unknown as typeof HTMLCanvasElement.prototype.getContext;

    const tile = (): TileView => ({ explored: true, visible: true, terrain: 'Plains', owner: 0, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: null });
    const unit = {
      id: 7, owner: 0, kind: 'Spearman', military: true, pos: { q: 2, r: 2 },
      hp: 100, moves_left: 2, max_moves: 2, strength: 10, level: 2, xp: 0,
    } as unknown as UnitView;
    const city: CityView = {
      id: 1, owner: 0, name: 'Rome', pos: { q: 2, r: 2 }, population: 3, hp: 100, max_hp: 100,
      visible: true, is_capital: true,
    } as CityView;
    const view = {
      me: 0, team: 0, turn: 5, width: 6, height: 6,
      tiles: Array.from({ length: 36 }, tile),
      players: [{ id: 0, name: 'Rome', faction: 'Rome', era: 1, team: 0, alive: true }],
      units: [unit],
      cities: [city],
      barbarian_camps: [],
    } as unknown as PlayerView;
    const plan: MomentPlan = {
      total: 3000, shown: Infinity, founds: [], builds: [], tiles: [], flips: [], grows: [], roads: [], improves: [],
      reveals: [], seals: [], walls: [], capitals: [], glints: [{ unit: 7, t: 1000, seed: 1 }],
    };
    const center = hexToPixel(unit.pos, HEX_SIZE);
    const posed = { x: center.x + 14, y: center.y - 6 };

    const run = (cam: Camera, modeledUnits?: ReadonlyMap<number, Pt>) => {
      const { ctx, fills } = makeStubCtx();
      const input: RenderInput = {
        view, cam, width: 1000, height: 600, dpr: 1, time: 1450, hover: null,
        selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
        pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(),
        seatColor: '#8c3a32', reducedMotion: false,
        moments: { plan, t: 1450, hold: holdAt(plan, 1450) },
        ...(modeledUnits ? { modeledUnits } : {}),
      };
      draw(ctx, input);
      return fills.filter((f) => f.style === '#fff6da' && f.clipArc);
    };

    // 3D near zoom: the glint is clipped to the badge's cloth.
    const board = new Board(tableStandIn(6, 6));
    const cam3d: Camera = { x: center.x, y: center.y, zoom: 1.2, table: { board, lean: 45, turn: 15 } };
    board.look(cam3d, 1000, 600);
    const expectedSpot = pieceSpot(cam3d, 1000, 600, posed, pieceHeight(view, unit, 'Rome'));
    const ground3d = worldToScreen(cam3d, 1000, 600, center.x, center.y);
    const glints3d = run(cam3d, new Map([[7, posed]]));
    expect(glints3d).toHaveLength(1);
    expect(glints3d[0]!.clipArc!.x).toBeCloseTo(expectedSpot.badge.x, 4);
    const cloth = (zoom: number) => { const { top, bottom } = standardBox(badgeRadius(HEX_SIZE * zoom), 2); return { mid: (top + bottom) / 2, half: (bottom - top) / 2 }; };
    expect(glints3d[0]!.clipArc!.y).toBeCloseTo(expectedSpot.badge.y + cloth(cam3d.zoom).mid, 4);
    expect(glints3d[0]!.clipArc!.y).toBeLessThan(ground3d.y - 20);
    expect(glints3d[0]!.clipArc!.r).toBeCloseTo(cloth(cam3d.zoom).half, 4);

    // 3D far zoom on a city hex: glint follows the city-seal corner badge.
    const cam3dFar: Camera = { x: center.x, y: center.y, zoom: 0.35, table: { board, lean: 45, turn: 15 } };
    board.look(cam3dFar, 1000, 600);
    const farHexPx = HEX_SIZE * cam3dFar.zoom;
    const farCenter = worldToScreen(cam3dFar, 1000, 600, center.x, center.y);
    const glints3dFar = run(cam3dFar, new Map([[7, posed]]));
    expect(glints3dFar).toHaveLength(1);
    expect(glints3dFar[0]!.clipArc!.x).toBeCloseTo(farCenter.x + sealRadius(farHexPx) * 0.8 + 3, 4);
    expect(glints3dFar[0]!.clipArc!.y).toBeCloseTo(farCenter.y + sealRadius(farHexPx) * 0.7 + 3 + cloth(cam3dFar.zoom).mid, 4);
    expect(glints3dFar[0]!.clipArc!.r).toBeCloseTo(cloth(cam3dFar.zoom).half, 4);

    // 2D unchanged: glint clips at ground hex center with tokenHalf(hexPx) * 1.15.
    const cam2d: Camera = { x: center.x, y: center.y, zoom: 1.2 };
    const glints2d = run(cam2d);
    expect(glints2d).toHaveLength(1);
    const expected2d = worldToScreen(cam2d, 1000, 600, center.x, center.y);
    expect(glints2d[0]!.clipArc!.x).toBeCloseTo(expected2d.x, 4);
    expect(glints2d[0]!.clipArc!.y).toBeCloseTo(expected2d.y, 4);
    expect(glints2d[0]!.clipArc!.r).toBeCloseTo(tokenHalf(HEX_SIZE * cam2d.zoom) * 1.15, 4);
  } finally {
    vi.stubGlobal('OffscreenCanvas', origOffscreen);
    vi.stubGlobal('Path2D', origPath2D);
    HTMLCanvasElement.prototype.getContext = origGetContext;
  }
});
