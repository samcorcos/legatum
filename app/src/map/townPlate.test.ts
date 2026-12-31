// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel, tileIndex } from '../hex';
import type { PlayerView } from '../types';
import { AIR_BEHIND, AIR_BESIDE, HEX_SIZE, townStack } from './grid';
import { drawBanner } from './sprites';
import { BANNER_FOCUS_ALPHA, BANNER_HEALTH_MIN_ALPHA, BANNER_OVERLAP_ALPHA, bannerReach, cityBanners, draw, type RenderInput } from './render';
import { drawSiegeBadge, siegeRingBox } from './siegeMark';
import { tableStandIn } from './tableStandIn';
import { Board, type Camera } from './view';
import { drawWonderBadges } from './wonderArt';

vi.mock('./sprites', async (original) => { const real = await original<typeof import('./sprites')>(); return { ...real, drawBanner: vi.fn(real.drawBanner) }; });
vi.mock('./wonderArt', async (original) => { const real = await original<typeof import('./wonderArt')>(); return { ...real, drawWonderBadges: vi.fn(real.drawWonderBadges) }; });
vi.mock('./siegeMark', async (original) => ({ ...await original<object>(), drawSiegeBadge: vi.fn() }));
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

const some = { addColorStop() {}, setTransform() {} }, pixels = () => ({ data: new Uint8ClampedArray(16) });
/** Rome alone on a small map, seen on the leaned table. */
function rome(city: object = {}, era = 1, lean = 45) {
  const ctx = new Proxy({ canvas: { width: 1000, height: 600 }, getTransform: () => ({ a: 1 }), measureText: () => ({ width: 20 }), createLinearGradient: () => some, createRadialGradient: () => some, createPattern: () => some, getImageData: pixels, createImageData: pixels } as Record<PropertyKey, unknown>, { get: (o, k) => o[k] ?? (() => {}), set: () => true }) as unknown as CanvasRenderingContext2D;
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

const shot = (o: ReturnType<typeof rome>, more: object = {}) => draw(o.ctx, { view: o.view, cam: o.cam, width: 1000, height: 600, dpr: 1, time: 0, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
  pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), seatColor: '#8c3a32', reducedMotion: true, ...more } as unknown as RenderInput);

it.each([false, true])('keeps the wing disc, count and order clear of the selected bomber (capital %s)', (capital) => {
  for (const zoom of [1.25, 2.4]) for (const count of [0, 1, 2]) {
    const o = rome({ population: 14, original_capital: capital, original_capital_of: capital ? 0 : null }, 7, 50);
    const { cam, view, ctx } = o, pos = view.cities[0]!.pos, at = hexToPixel(pos, HEX_SIZE);
    cam.zoom = zoom;
    cam.table!.board.look(cam, 1440, 900);
    view.aircraft = [{ id: 9, owner: 0, city: 1, kind: 'JetBomber', hp: 100 }];
    view.units = ['Tank', 'Settler'].slice(0, count).map((kind, id) => ({ id, kind, owner: 0, pos, military: !id, hp: 100, level: 0 })) as PlayerView['units'];
    const place = (slot: number) => ({ x: at.x + townStack(slot).x, y: at.y + townStack(slot).y });
    const modeledUnits = new Map([[0, place(count === 1 ? 1 : 0)], [1, place(1)], [9, count ? place(count === 1 ? AIR_BESIDE : AIR_BEHIND) : at]]);
    const arcs: number[][] = [];
    Object.defineProperty(ctx, 'arc', { value: (x: number, y: number, r: number) => arcs.push([x, y, r]) });
    const frame = (selectedAir: number | null) => {
      arcs.length = 0;
      const result = shot(o, { width: 1440, height: 900, selectedAir, modeledUnits, modeledCities: new Set([14]), wingMarks: new Map([[1, 'guard']]) });
      const i = arcs.findIndex((a, k) => a[2] === 12 && arcs[k + 1]?.[2] === 6 && arcs[k + 2]?.[2] === 7);
      expect(i).toBeGreaterThanOrEqual(0);
      return { ...result, marks: arcs.slice(i, i + 3) };
    };
    const normal = frame(null), selected = frame(9), flag = selected.unitHits.find(u => u.id === 9)!.rect;
    const gap = ([x, y, r]: number[]) => Math.hypot(Math.max(flag.x - x!, 0, x! - flag.x - flag.w), Math.max(flag.y - y!, 0, y! - flag.y - flag.h)) - r!;
    expect(Math.min(...selected.marks.map(gap)), `zoom ${zoom}, ${count} units`).toBeGreaterThan(0);
    if (normal.marks.every(m => gap(m) > 1)) expect(selected.marks).toEqual(normal.marks);
  }
});

it.each([false, true])('the room kept for a city\'s sign is where the 3D map draws it (under attack: %s)', (attacked) => {
  for (const [era, population, lean] of [[1, 3, 45], [9, 13, 25], [9, 13, 60]]) {
    const o = rome({ population }, era, lean), siege = new Map(attacked ? [[1, 'now' as const]] : []), modeledCities = new Set([14]);
    const { bannerRects } = shot(o, { siege, modeledCities }), plate = bannerRects[0]!, drawn = attacked ? siegeRingBox(plate) : plate;
    const room = bannerReach(o.view.cities[0]!, { view: o.view, siege, modeledCities }, o.cam.zoom, { cam: { ...o.cam, x: o.cam.x + 90 }, w: 1000, h: 600 });
    const p = o.cam.table!.board.place(o.cam, 1000, 600, o.cam.x, o.cam.y);
    expect(Math.abs(p.y - room.top - drawn.y)).toBeLessThan(1.5);
    expect(Math.abs(p.x - room.left - drawn.x)).toBeLessThan(1.5);
  }
});

it('fades the alarm badge over a unit under it, and only there', () => {
  const o = rome(), siege = new Map([[1, 'now']]), at = o.view.cities[0]!.pos;
  let alpha = 1;
  const ctx = new Proxy(o.ctx, { set: (_, k, v) => { if (k === 'globalAlpha') alpha = v as number; return true; } });
  const badge = (x: number, y: number) => {
    const p = hexToPixel(at, HEX_SIZE), seen: number[] = [];
    vi.mocked(drawSiegeBadge).mockImplementation(() => { seen.push(alpha); });
    shot({ ...o, ctx, view: { ...o.view, units: [{ id: 8, owner: 0, pos: { q: 3, r: 1 }, kind: 'Archer', military: true, hp: 100, level: 1 }] as unknown as PlayerView['units'] } }, { siege, modeledUnits: new Map([[8, { x: p.x + x, y: p.y + y }]]) });
    return seen[0];
  };
  const { bannerRects } = shot(o, { siege }), plate = bannerRects[0]!, w = plate.w / 2 / o.cam.zoom;
  expect(badge(w + 90, 0)).toBe(1);
  // Under the banner but not under its badge, then under the badge but not the banner.
  expect(badge(-w, 0)).toBe(BANNER_HEALTH_MIN_ALPHA);
  expect(badge(w + 18, -30)).toBe(BANNER_OVERLAP_ALPHA);
  expect(vi.mocked(drawBanner).mock.lastCall![7]).toBe(1);
});

it('measuring a zoomed-out city leaves the names on the 3D map as they are', () => {
  const o = rome(), city = o.view.cities[0]!, at = [[2, 2], [1, 2], [3, 2], [2, 1], [3, 1], [1, 3], [2, 3]];
  const view = { ...o.view, cities: at.map(([q, r], id) => ({ ...city, id, pos: { q, r }, name: 'Lucerne' })) } as PlayerView, cam = { ...o.cam, zoom: 0.3 };
  const nameless = (moves: boolean) => cityBanners(view, cam, 1000, 600, 1, 'atlas', null, new Map(), () => null, undefined, undefined, undefined, null, [], moves).filter((i) => !i.far!.name).map((i) => i.c.id);
  const before = nameless(false);
  expect(before.length).toBeGreaterThan(0);
  for (const id of before) bannerReach(view.cities[id]!, { view }, cam.zoom, { cam, w: 1000, h: 600 });
  expect(nameless(true)).toEqual(before);
});
