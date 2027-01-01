// @vitest-environment happy-dom
// The flat 2D map zoomed out: what a counter and a city's seal show (render.ts, sprites.ts).
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { hexToPixel } from '../hex';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { PlayerView } from '../types';
import { HEX_SIZE, sealRadius } from './grid';
import { draw, type RenderInput } from './render';
import { drawSiegeBadge } from './siegeMark';
import { drawTokenHealth, sealSprite, type BannerSpec } from './sprites';
import { ATLAS, mapPlayerColor } from './style';
import { symbolInk } from './unitStandard';

vi.mock('./sprites', async (original) => ({ ...await original<object>(), drawTokenHealth: vi.fn() }));
vi.mock('./siegeMark', async (original) => ({ ...await original<object>(), drawSiegeBadge: vi.fn() }));

let log: { op: string; fill: string; font: string; args: unknown[] }[];
const paper = () => {
  const own: Record<PropertyKey, unknown> = { canvas: { width: 1000, height: 600 }, measureText: (s: string) => ({ width: s.length * 6 }), getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }), getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }) };
  for (const op of ['fill', 'fillText']) own[op] = (...args: unknown[]) => log.push({ op, fill: String(own.fillStyle), font: String(own.font), args });
  return new Proxy(own, { get: (o, k) => k in o ? o[k] : () => {}, set: (o, k, v) => { o[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
};
beforeEach(() => {
  log = []; vi.mocked(drawTokenHealth).mockClear(); vi.mocked(drawSiegeBadge).mockClear();
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} ellipse() {} rect() {} addPath() {} });
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => paper() as never);
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

const far = (view: PlayerView, zoom = 0.3, more: Partial<RenderInput> = {}) => {
  const at = hexToPixel({ q: 6, r: 5 }, HEX_SIZE);
  draw(paper(), { view, cam: { x: at.x, y: at.y, zoom }, width: 1000, height: 600, dpr: 1, time: 1000, pulseTime: 1000, hover: null, lens: 'default', selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
    pendingLines: [], pendingMarks: new Map(), seatColor: '#8b2d2d', cues: [], pings: [], rangedTiles: null, reachFrom: null, territory: null, improve: null, place: null, unitPos: new Map(), idle: false, reducedMotion: true, ...more } as unknown as RenderInput);
};

it('shows the health of a wounded unit by itself, and none on the counter of a group', async () => {
  const view = await arenaView('Rome');
  addUnit(view, 0, 'Archer', { q: 6, r: 5 }, { hp: 40 });
  far(view);
  expect(drawTokenHealth).toHaveBeenCalledTimes(1);
  vi.mocked(drawTokenHealth).mockClear();
  addUnit(view, 0, 'Archer', { q: 7, r: 5 }, { hp: 40 });
  far({ ...view, units: [...view.units] });
  expect(drawTokenHealth).not.toHaveBeenCalled();
});

it('fills a seal with its owner\'s colour on the flat map only, with a number that can be read', () => {
  const city: BannerSpec = { owner: 0, name: 'Roma', pop: 12, color: mapPlayerColor(0), capital: null, goal: null, selected: false, glyph: null, wallTier: 2 } as BannerSpec;
  const look = (flat: boolean) => { log = []; const seal = sealSprite('atlas', city, 6, 1, flat); return { seal, disc: log.filter((l) => l.op === 'fill')[1]!.fill, number: log.find((l) => l.op === 'fillText')! }; };
  const solid = look(false), flat = look(true);
  expect(flat.seal).not.toBe(solid.seal);
  expect(solid.disc).toBe(ATLAS.seat.plate);
  expect(flat.disc).toBe(mapPlayerColor(0));
  expect(flat.number.fill).toBe(symbolInk(mapPlayerColor(0)));
  expect(parseFloat(flat.number.font.split(' ')[1]!)).toBeGreaterThanOrEqual(9);
  expect(sealSprite('atlas', city, 6, 1)).toBe(solid.seal);
});

it.each([[7, 0.3], [11, 0.5]])('keeps the badge of a city under attack clear of a number of two digits (seal of %i px)', async (radius, zoom) => {
  expect(sealRadius(HEX_SIZE * zoom)).toBe(radius);
  const view = await arenaView('Rome'), city = addCity(view, 0, 'Roma', { q: 6, r: 5 });
  city.population = 12;
  far(view, zoom, { siege: new Map([[city.id, 'now']]) });
  const [, x, y, r] = vi.mocked(drawSiegeBadge).mock.calls[0]!, px = parseFloat(log.find((l) => l.op === 'fillText' && l.args[0] === '12')!.font.split(' ')[1]!);
  // The map's middle is the city's. Two bold digits are 1.2 of their size wide and 0.75 high, and the badge has a white rim of 2 px.
  const dx = Math.max(0, Math.abs(x - 500) - px * 0.6), dy = Math.max(0, Math.abs(y - 300) - px * 0.375);
  expect(Math.hypot(dx, dy)).toBeGreaterThanOrEqual(r + 2);
});
