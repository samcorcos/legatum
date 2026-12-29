// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel, tileIndex } from '../hex';
import type { PlayerView } from '../types';
import { HEX_SIZE } from './grid';
import { draw, type RenderInput } from './render';
import { tableStandIn } from './tableStandIn';
import { Board, type Camera } from './view';
import { drawWonderBadges } from './wonderArt';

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

it('while a city plate slides to a new place the marks round it keep theirs, and look again once it is there', () => {
  const { ctx, view, cam } = rome();
  const frame = (time: number, panels: RenderInput['panels']) => {
    vi.mocked(drawWonderBadges).mockClear();
    const { platesSlide, bannerRects } = draw(ctx, { view, cam, width: 1000, height: 600, dpr: 1, time, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), seatColor: '#8c3a32', reducedMotion: false, panels } as RenderInput);
    return { slides: platesSlide, plate: bannerRects[0]!, held: vi.mocked(drawWonderBadges).mock.lastCall![11] };
  };
  const none: RenderInput['panels'] = [];
  frame(1000, none);
  const start = frame(1020, none);
  expect(start).toMatchObject({ slides: false, held: false });
  // A panel opens over the plate, and the view does not move.
  const { x, y, w, h } = start.plate, over = [{ x: x - 20, y: y - 60, w: w + 40, h: h + 70 }];
  const during = [1040, 1080, 1120].map((t) => frame(t, over));
  for (const f of during) expect(f).toMatchObject({ slides: true, held: true });
  expect(during[2]!.plate.y).not.toBe(during[0]!.plate.y);
  expect(frame(1300, over)).toMatchObject({ slides: false, held: false });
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
