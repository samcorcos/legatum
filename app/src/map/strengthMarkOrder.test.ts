// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { hexToPixel } from '../hex';
import { addUnit, arenaView } from '../test/arenaView';
import { HEX_SIZE, PIP_HALF, tokenHalf } from './grid';
import { draw, type RenderInput } from './render';
import { ATLAS } from './style';

interface DrawEvent {
  op: 'drawImage' | 'rect' | 'roundRect' | 'arc';
  x: number;
  y: number;
  w: number;
  h: number;
  fillStyle: string;
}

function recordingCtx() {
  const events: DrawEvent[] = [];
  const grad = { addColorStop: () => {} };
  let lastPath: { op: 'rect' | 'roundRect' | 'arc'; x: number; y: number; w: number; h: number } | null = null;
  let fillStyle = '';

  const base: Record<PropertyKey, unknown> = {
    canvas: { width: 1000, height: 600 },
    get fillStyle() { return fillStyle; },
    set fillStyle(v: string) { fillStyle = v; },
    measureText: (t: string) => ({ width: t.length * 7 }),
    createLinearGradient: () => grad,
    createRadialGradient: () => grad,
    getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
    createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
    getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
    beginPath() { lastPath = null; },
    rect(x: number, y: number, w: number, h: number) { lastPath = { op: 'rect', x, y, w, h }; },
    roundRect(x: number, y: number, w: number, h: number) { lastPath = { op: 'roundRect', x, y, w, h }; },
    arc(x: number, y: number, r: number) { lastPath = { op: 'arc', x: x - r, y: y - r, w: 2 * r, h: 2 * r }; },
    fill() {
      if (lastPath) events.push({ ...lastPath, fillStyle });
    },
    drawImage(img: { width?: number; height?: number }, ...args: number[]) {
      let x = 0, y = 0, w = img?.width ?? 0, h = img?.height ?? 0;
      if (args.length === 2) [x, y] = args;
      else if (args.length === 4) [x, y, w, h] = args;
      else if (args.length === 8) [, , , , x, y, w, h] = args;
      events.push({ op: 'drawImage', x, y, w, h, fillStyle: '' });
    },
  };

  const ctx = new Proxy(base as unknown as CanvasRenderingContext2D, {
    get(target, prop) {
      if (prop in target) return (target as unknown as Record<PropertyKey, unknown>)[prop];
      return () => {};
    },
    set(target, prop, value) {
      (target as unknown as Record<PropertyKey, unknown>)[prop] = value;
      return true;
    },
  });
  return { ctx, events };
}

function makeInput(view: RenderInput['view'], selectedUnit: number, cam: { x: number; y: number; zoom: number }): RenderInput {
  return {
    view,
    cam,
    width: 1000,
    height: 600,
    dpr: 1,
    time: 1000,
    pulseTime: 1000,
    hover: null,
    lens: 'default',
    lensTiles: undefined,
    overlays: undefined,
    selectedUnit,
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
    spriteMode: 'off',
    spriteIdle: false,
    idle: false,
    idleT: 1000,
    reducedMotion: true,
  };
}

describe('stronger/weaker mark draw order (#2484)', () => {
  const OrigPath2D = globalThis.Path2D;
  const OrigOffscreenCanvas = globalThis.OffscreenCanvas;

  beforeEach(() => {
    class StubPath2D {
      moveTo() {}
      lineTo() {}
      closePath() {}
      arc() {}
      ellipse() {}
      rect() {}
      addPath() {}
    }
    vi.stubGlobal('Path2D', StubPath2D);
    vi.stubGlobal('OffscreenCanvas', undefined);
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => recordingCtx().ctx);
  });

  afterEach(() => {
    vi.stubGlobal('Path2D', OrigPath2D);
    vi.stubGlobal('OffscreenCanvas', OrigOffscreenCanvas);
    vi.restoreAllMocks();
  });

  it('draws far-zoom strength marks after all unit roundels so a unit directly to the right never covers them at 0.3 zoom', async () => {
    const view = await arenaView('Rome');
    // Selected unit adjacent to enemy A; unit B stands directly to A's right on the same row.
    const mine = addUnit(view, 0, 'Spearman', { q: 5, r: 5 });
    const enemyA = addUnit(view, 2, 'Knight', { q: 6, r: 5 });
    const unitB = addUnit(view, 2, 'Spearman', { q: 7, r: 5 });
    // Ensure A comes before B in draw order (same row r=5, A is to the left of B).
    expect(view.units.findIndex((u) => u.id === enemyA.id)).toBeLessThan(
      view.units.findIndex((u) => u.id === unitB.id),
    );

    const wpA = hexToPixel(enemyA.pos, HEX_SIZE);
    const wpB = hexToPixel(unitB.pos, HEX_SIZE);
    const zoom = 0.3;
    const screenA = { x: 500, y: 300 };
    const screenB = { x: 500 + (wpB.x - wpA.x) * zoom, y: 300 + (wpB.y - wpA.y) * zoom };

    const { ctx, events } = recordingCtx();
    draw(ctx, makeInput(view, mine.id, { x: wpA.x, y: wpA.y, zoom }));

    // Unit B's far pip is blitted as a cached sprite centred on screenB (size ~22-24 px).
    const unitBPipIdx = events.findLastIndex(
      (e) => e.op === 'drawImage'
        && e.w > 12 && e.w < 60
        && Math.abs(e.x + e.w / 2 - screenB.x) < 2
        && Math.abs(e.y + e.h / 2 - screenB.y) < 2,
    );
    expect(unitBPipIdx).toBeGreaterThan(-1);

    // Enemy A's stronger mark (Knight > Spearman -> ATLAS.tone.bad) is centred at (screenA.x + PIP_HALF + 6, screenA.y - PIP_HALF).
    const chipCx = screenA.x + PIP_HALF + 6;
    const chipCy = screenA.y - PIP_HALF;
    const enemyAChipIdx = events.findIndex(
      (e) => e.op === 'roundRect'
        && e.fillStyle === ATLAS.tone.bad
        && Math.abs(e.x + e.w / 2 - chipCx) < 1.5
        && Math.abs(e.y + e.h / 2 - chipCy) < 1.5,
    );
    expect(enemyAChipIdx).toBeGreaterThan(-1);

    // Confirm the overlap actually occurs at 0.3 zoom: A's strength chip right edge reaches inside B's roundel.
    const chipEvent = events[enemyAChipIdx];
    expect(chipEvent.x + chipEvent.w).toBeGreaterThan(screenB.x - (PIP_HALF + 1));

    // A's strength mark MUST be drawn AFTER B's unit roundel.
    expect(enemyAChipIdx).toBeGreaterThan(unitBPipIdx);
  });

  it('draws close-zoom strength marks after all unit tokens so a neighbouring unit never covers them', async () => {
    const view = await arenaView('Rome');
    const mine = addUnit(view, 0, 'Spearman', { q: 5, r: 5 });
    const enemyA = addUnit(view, 2, 'Knight', { q: 6, r: 5 });
    const unitB = addUnit(view, 2, 'Spearman', { q: 7, r: 5 });

    const wpA = hexToPixel(enemyA.pos, HEX_SIZE);
    const wpB = hexToPixel(unitB.pos, HEX_SIZE);
    const zoom = 1.0;
    const tw = tokenHalf(HEX_SIZE * zoom);
    const screenA = { x: 500, y: 300 };
    const screenB = { x: 500 + (wpB.x - wpA.x) * zoom, y: 300 + (wpB.y - wpA.y) * zoom };

    const { ctx, events } = recordingCtx();
    draw(ctx, makeInput(view, mine.id, { x: wpA.x, y: wpA.y, zoom }));

    // Unit B's close-zoom token is blitted as a cached sprite centred on screenB.
    const unitBTokenIdx = events.findLastIndex(
      (e) => e.op === 'drawImage'
        && e.w > 20 && e.w < 120
        && Math.abs(e.x + e.w / 2 - screenB.x) < 4
        && Math.abs(e.y + e.h / 2 - screenB.y) < 4,
    );
    expect(unitBTokenIdx).toBeGreaterThan(-1);

    // Enemy A's stronger mark (red chip with numeric delta) sits at (screenA.x + tw * 0.95 + 5, screenA.y - tw * 0.85 - 5)
    // and MUST be drawn AFTER unit B's token.
    const chipCx = screenA.x + tw * 0.95 + 5;
    const chipCy = screenA.y - tw * 0.85 - 5;
    const enemyAChipIdx = events.findIndex(
      (e) => e.op === 'roundRect'
        && e.fillStyle === ATLAS.tone.bad
        && Math.abs(e.x + e.w / 2 - chipCx) < 2
        && Math.abs(e.y + e.h / 2 - chipCy) < 2,
    );
    expect(enemyAChipIdx).toBeGreaterThan(-1);
    expect(enemyAChipIdx).toBeGreaterThan(unitBTokenIdx);
  });
});
