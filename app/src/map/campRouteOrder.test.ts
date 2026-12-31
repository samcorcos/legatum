// @vitest-environment happy-dom
// A move into a barbarian camp shows its arrival marker: the camp's badge is drawn before the route (#3619).
import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel } from '../hex';
import { addUnit, arenaView } from '../test/arenaView';
import { HEX_SIZE } from './grid';
import { draw, type RenderInput } from './render';

const CAMP = vi.hoisted(() => ({ width: 128, height: 128 }));
vi.mock('../icons', async (original) => ({ ...await original<typeof import('../icons')>(), tintedIcon: (name: string) => (name === 'ui-camp' ? CAMP : null) }));

/** `texts` false for the canvases of the land and of ready-made marks: only the camp counts there. */
function recordingCtx(log: string[] = [], texts = true) {
  const grad = { addColorStop: () => {} };
  const base: Record<PropertyKey, unknown> = {
    canvas: { width: 1000, height: 600 },
    measureText: (t: string) => ({ width: t.length * 7 }),
    createLinearGradient: () => grad, createRadialGradient: () => grad,
    createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
    getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
    getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
    drawImage: (img: unknown) => { if (img === CAMP) log.push('camp'); },
    fillText: (t: string) => { if (texts) log.push(`text ${t}`); },
  };
  return new Proxy(base as unknown as CanvasRenderingContext2D, {
    get: (target, prop) => (prop in target ? (target as unknown as Record<PropertyKey, unknown>)[prop] : () => {}),
    set: (target, prop, value) => { (target as unknown as Record<PropertyKey, unknown>)[prop] = value; return true; },
  });
}

afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

it.each([1, 0.3])('draws the camp under the turn roundel at zoom %s', async (zoom) => {
  const log: string[] = [];
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} ellipse() {} rect() {} addPath() {} });
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => recordingCtx(log, false) as never);
  const view = await arenaView('Rome');
  const archer = addUnit(view, 0, 'Archer', { q: 5, r: 5 }), camp = { q: 6, r: 5 };
  view.barbarian_camps = [{ pos: camp, visible: true }];
  const at = hexToPixel(camp, HEX_SIZE);
  draw(recordingCtx(log), {
    view, cam: { x: at.x, y: at.y, zoom }, width: 1000, height: 600, dpr: 1, time: 1000, pulseTime: 1000, hover: null, lens: 'default',
    selectedUnit: archer.id, selectedCity: null, path: [{ hex: camp, endsTurn: true, turn: 2 }], pathAttack: false, pathUnreachable: null,
    pendingLines: [], pendingMarks: new Map(), seatColor: '#8b2d2d', cues: [], pings: [], rangedTiles: null, reachFrom: null, territory: null,
    improve: null, place: null, unitPos: new Map(), idle: false, reducedMotion: true,
  } as unknown as RenderInput);
  expect(log.filter((x) => x === 'camp' || x === 'text II')).toEqual(['camp', 'text II']);
});
