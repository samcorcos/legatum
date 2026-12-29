// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel, tileIndex } from '../hex';
import type { PlayerView } from '../types';
import { HEX_SIZE } from './grid';
import { drawBanner } from './sprites';
import { BANNER_FOCUS_ALPHA, BANNER_OVERLAP_ALPHA, draw, type RenderInput } from './render';
import { tableStandIn } from './tableStandIn';
import { Board, type Camera } from './view';
import { drawWonderBadges } from './wonderArt';

vi.mock('./sprites', async (original) => { const real = await original<typeof import('./sprites')>(); return { ...real, drawBanner: vi.fn(real.drawBanner) }; });
vi.mock('./wonderArt', async (original) => { const real = await original<typeof import('./wonderArt')>(); return { ...real, drawWonderBadges: vi.fn(real.drawWonderBadges) }; });
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

const some = { addColorStop() {}, setTransform() {} }, pixels = () => ({ data: new Uint8ClampedArray(16) });
/** Rome alone on a small map, seen on the leaned table. */
function rome(city: object = {}, era = 1, lean = 45) {
  const ctx = new Proxy({ canvas: { width: 1000, height: 600 }, measureText: () => ({ width: 20 }), createLinearGradient: () => some, createRadialGradient: () => some, createPattern: () => some, getImageData: pixels, createImageData: pixels } as Record<PropertyKey, unknown>, { get: (o, k) => o[k] ?? (() => {}), set: () => true }) as unknown as CanvasRenderingContext2D;
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} });
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as never);
  const view = {
    me: 0, team: 0, turn: 5, width: 6, height: 6, units: [], barbarian_camps: [],
    tiles: Array.from({ length: 36 }, (_, i) => ({ explored: true, visible: true, terrain: 'Plains', owner: 0, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: i === 13 ? 'Uluru' : null })),
    players: [{ id: 0, name: 'Rome', faction: 'Rome', era, team: 0, alive: true }],
    cities: [{ id: 1, owner: 0, name: 'Rome', pos: { q: 2, r: 2 }, population: 3, hp: 100, max_hp: 100, visible: true, is_capital: true, ...city }],
  } as unknown as PlayerView;
  const board = new Board(tableStandIn(6, 6)), cam: Camera = { ...hexToPixel({ q: 2, r: 2 }, HEX_SIZE), zoom: 1.2, table: { board, lean, turn: 0 } };
  board.look(cam, 1000, 600);
  return { ctx, view, cam };
}

it.each([false, true])('keeps the banner above Rome as a unit arrives, is selected and leaves (touch %s)', (touch) => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: touch && query === '(pointer: coarse)' }));
  const { ctx, view, cam } = rome();
  const pos = view.cities[0]!.pos;
  const frame = (present: boolean, selectedUnit: number | null = null, hover: typeof pos | null = null, offset = 0, selectedCity: number | null = null) => {
    const center = hexToPixel(pos, HEX_SIZE);
    const modeledUnits = new Map([[8, { x: center.x + offset, y: center.y }]]);
    const units = present ? [{ id: 8, owner: 0, pos, kind: 'Archer', military: true, hp: 100, level: 1 }] : [];
    vi.mocked(drawBanner).mockClear();
    const { bannerRects } = draw(ctx, { view: { ...view, units }, cam, width: 1000, height: 600, dpr: 1, time: 1000, hover, selectedUnit, selectedCity, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), seatColor: '#8c3a32', reducedMotion: false, modeledUnits, modeledCities: new Set([tileIndex(pos, 6, 6)]) } as unknown as RenderInput);
    return { plate: bannerRects[0]!, alpha: vi.mocked(drawBanner).mock.lastCall![7] };
  };
  const clear = frame(false);
  expect(clear.alpha).toBe(1);
  // Its miniature is still on the way to the city.
  expect(frame(true, null, null, 180)).toEqual(clear);
  expect(frame(true)).toEqual({ ...clear, alpha: BANNER_OVERLAP_ALPHA });
  expect(frame(true, 8)).toEqual({ ...clear, alpha: BANNER_FOCUS_ALPHA });
  expect(frame(true, null, pos)).toEqual({ ...clear, alpha: touch ? BANNER_OVERLAP_ALPHA : BANNER_FOCUS_ALPHA });
  expect(frame(true, null, null, 0, view.cities[0]!.id).alpha).toBe(BANNER_OVERLAP_ALPHA);
  expect(frame(false)).toEqual(clear);
});

it('the plate, and the wonder label beside, make room for the towers of a late city that stands solid, in its owner\'s age', () => {
  const shown = (era: number, solid: boolean) => {
    const { ctx, view, cam } = rome({ population: 13 }, era, 25);
    vi.mocked(drawWonderBadges).mockClear();
    const { bannerRects } = draw(ctx, { view, cam, width: 1000, height: 600, dpr: 1, time: 0, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), seatColor: '#8c3a32', reducedMotion: true, modeledCities: new Set(solid ? [tileIndex({ q: 2, r: 2 }, 6, 6)] : []) } as unknown as RenderInput);
    return { top: bannerRects[0]!.y, towns: vi.mocked(drawWonderBadges).mock.lastCall![12]! };
  };
  const old = shown(1, true), late = shown(9, true);
  expect(old.top - late.top).toBeGreaterThan(30);
  expect(old.towns).toHaveLength(1);
  expect(late.towns).toHaveLength(2);
  // A painted town is as high in every age.
  expect(shown(9, false).top).toBe(shown(1, false).top);
});
