// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel, tileIndex } from '../hex';
import type { PlayerView } from '../types';
import { AIR_BEHIND, AIR_BESIDE, HEX_SIZE, townStack } from './grid';
import { bannerMetersSize, drawBanner, drawBannerMeters } from './sprites';
import { BANNER_FOCUS_ALPHA, BANNER_HEALTH_MIN_ALPHA, BANNER_OVERLAP_ALPHA, bannerReach, cityBanners, draw, offWorks, releaseSurfaceMarks, type RenderInput } from './render';
import type { CombatPlan } from './combatFx';
import { drawSiegeBadge, drawSiegeBar, drawSiegeRing, siegeRingBox } from './siegeMark';
import { BANNER_FIGHT_ALPHA } from './signFade';
import { tableStandIn } from './tableStandIn';
import { Board, type Camera } from './view';
import { drawWonderBadges } from './wonderArt';

vi.mock('./sprites', async (original) => { const real = await original<typeof import('./sprites')>(); return { ...real, drawBanner: vi.fn(real.drawBanner), drawBannerMeters: vi.fn(real.drawBannerMeters) }; });
vi.mock('./wonderArt', async (original) => { const real = await original<typeof import('./wonderArt')>(); return { ...real, drawWonderBadges: vi.fn(real.drawWonderBadges) }; });
vi.mock('./siegeMark', async (original) => ({ ...await original<object>(), drawSiegeBadge: vi.fn(), drawSiegeBar: vi.fn(), drawSiegeRing: vi.fn() }));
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
    const o = rome({ population }, era, lean), siege = new Map(attacked ? [[1, 'now' as const]] : []), modeledCities = new Set([tileIndex({ q: 2, r: 2 }, 6, 6)]);
    const { bannerRects } = shot(o, { siege, modeledCities }), plate = bannerRects[0]!, drawn = attacked ? siegeRingBox(plate) : plate;
    const room = bannerReach(o.view.cities[0]!, { view: o.view, siege, modeledCities }, o.cam.zoom, { cam: { ...o.cam, x: o.cam.x + 90 }, w: 1000, h: 600 });
    const p = o.cam.table!.board.place(o.cam, 1000, 600, o.cam.x, o.cam.y);
    expect(Math.abs(p.y - room.top - drawn.y)).toBeLessThan(1.5);
    expect(Math.abs(p.x - room.left - drawn.x)).toBeLessThan(1.5);
  }
});

it('a sign faded for the unit behind it still says Occupied (#4607)', () => {
  const o = rome({ occupied_from: 1 }), units = [{ id: 8, owner: 0, pos: { q: 2, r: 2 }, kind: 'Archer', military: true, hp: 100, level: 1 }];
  let alpha = 1;
  const ctx = new Proxy(o.ctx, { set: (_, k, v) => { if (k === 'globalAlpha') alpha = v as number; return true; } }), seen: [string, number][] = [];
  vi.mocked(drawBannerMeters).mockImplementation((_c, _l, meters) => { seen.push([meters[0]!.text, alpha]); return undefined as never; });
  shot({ ...o, ctx, view: { ...o.view, units } as unknown as PlayerView }, { modeledUnits: new Map([[8, hexToPixel({ q: 2, r: 2 }, HEX_SIZE)]]) });
  expect(vi.mocked(drawBanner).mock.lastCall![7]).toBe(BANNER_OVERLAP_ALPHA);
  expect(seen).toEqual([['Occupied', BANNER_HEALTH_MIN_ALPHA]]);
});

it('the Occupied sign has no progress bar (#4663)', () => {
  shot(rome({ occupied_from: 1 }));
  const [, look, meters, , , dpr] = vi.mocked(drawBannerMeters).mock.lastCall!;
  expect(meters[0]).toMatchObject({ text: 'Occupied', fraction: null });
  expect(bannerMetersSize(look, meters, dpr).w).toBeLessThan(bannerMetersSize(look, [{ ...meters[0]!, fraction: 0 }], dpr).w);
});

it('fades the alarm badge over a unit under it, and only there', () => {
  const o = rome(), siege = new Map([[1, 'now']]), at = o.view.cities[0]!.pos;
  let alpha = 1;
  const ctx = new Proxy(o.ctx, { set: (_, k, v) => { if (k === 'globalAlpha') alpha = v as number; return true; } });
  const badge = (x: number, y: number, t?: number) => {
    const p = hexToPixel(at, HEX_SIZE), seen: number[] = [];
    vi.mocked(drawSiegeBadge).mockImplementation(() => { seen.push(alpha); });
    shot({ ...o, ctx, view: { ...o.view, units: [{ id: 8, owner: 0, pos: { q: 3, r: 1 }, kind: 'Archer', military: true, hp: 100, level: 1 }] as unknown as PlayerView['units'] } }, { siege, modeledUnits: new Map([[8, { x: p.x + x, y: p.y + y }]]), ...(t === undefined ? {} : { reducedMotion: false, fx: { plan: queued(), t } }) });
    return seen[0];
  };
  const { bannerRects } = shot(o, { siege }), plate = bannerRects[0]!, w = plate.w / 2 / o.cam.zoom;
  expect(badge(w + 90, 0)).toBe(1);
  // Under the banner but not under its badge, then under the badge but not the banner.
  expect(badge(-w, 0)).toBe(BANNER_HEALTH_MIN_ALPHA);
  expect(badge(w + 18, -30)).toBe(BANNER_OVERLAP_ALPHA);
  // While that unit fights it nearly clears, and it comes back after.
  const [before, blow, after] = [0, 1000, 4000].map((t) => badge(w + 18, -30, t));
  expect(blow).toBeCloseTo(BANNER_FIGHT_ALPHA);
  expect([before, after]).toEqual([BANNER_OVERLAP_ALPHA, BANNER_OVERLAP_ALPHA]);
  expect(vi.mocked(drawBanner).mock.lastCall![7]).toBe(1);
});

it('measuring a zoomed-out city leaves the names on the 3D map as they are', () => {
  const o = rome(), city = o.view.cities[0]!, at = [[2, 2], [1, 2], [3, 2], [2, 1], [3, 1], [1, 3], [2, 3]];
  const view = { ...o.view, cities: at.map(([q, r], id) => ({ ...city, id, pos: { q, r }, name: 'Lucerne' })) } as PlayerView, cam = { ...o.cam, zoom: 0.3 };
  const nameless = (moves: boolean) => cityBanners(view, cam, 1000, 600, 1, 'atlas', null, new Map(), undefined, undefined, undefined, null, [], moves).filter((i) => !i.far!.name).map((i) => i.c.id);
  const before = nameless(false);
  expect(before.length).toBeGreaterThan(0);
  for (const id of before) bannerReach(view.cities[id]!, { view }, cam.zoom, { cam, w: 1000, h: 600 });
  expect(nameless(true)).toEqual(before);
});

it.each(['flat', 'table'])('room for a zoomed-out city counts its name on the side where it stands (%s)', (map) => {
  releaseSurfaceMarks();
  const { view, cam: table } = rome(), cam = { ...table, zoom: 0.4, ...map === 'flat' && { table: undefined } }, on = { cam, w: 1000, h: 600 };
  const cover = (flags: { x: number; y: number; w: number; h: number }[]) => cityBanners(view, cam, 1000, 600, 1, 'atlas', null, new Map(), undefined, undefined, undefined, null, flags)[0]!.cover;
  const right = cover([]), room = bannerReach(view.cities[0]!, { view }, cam.zoom, on);
  expect(room.right).toBeGreaterThan(room.left);
  // A unit stands on its right, and the name goes to the left. It stays there once the unit has left.
  cover([{ ...right, x: right.x + right.w - 12, w: 12 }]);
  const left = cover([]), moved = bannerReach(view.cities[0]!, { view }, cam.zoom, on);
  expect(left.x).toBeLessThan(right.x);
  expect(moved.left).toBeCloseTo(room.left + right.x - left.x);
  expect(moved.left).toBeGreaterThan(moved.right);
});

it('on the flat map zoomed out a name stands clear of the units in the field and of wonders, and selecting one moves no name', () => {
  const o = rome(), flat = { x: o.cam.x, y: o.cam.y, zoom: 0.4 }, at = (pos: { q: number; r: number }, id: number) => ({ id, owner: 0, pos, kind: 'Archer', military: true, hp: 100, level: 1 });
  const side = (units: object[], more: object = {}, game: object = {}) => {
    const { bannerRects } = draw(o.ctx, { view: { ...o.view, ...game, units }, cam: flat, width: 1000, height: 600, dpr: 1, time: 0, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), seatColor: '#8c3a32', reducedMotion: true, ...more } as unknown as RenderInput);
    const c = bannerRects[0]!;
    return Math.sign(c.x + c.w / 2 - 500);
  };
  const east = [at({ q: 3, r: 2 }, 8), at({ q: 4, r: 2 }, 9)];
  expect(side([])).toBe(1);
  expect(side(east)).not.toBe(1);
  expect(side(east, { selectedUnit: 8 })).toBe(side(east));
  // It stays there when they leave, but not in another view, an earlier turn or another game, which may not know of them.
  const moved = side(east);
  expect(side([])).toBe(moved);
  expect(side([], {}, { turn: 4 })).toBe(1);
  expect(side(east, {}, { observer: true })).toBe(moved);
  expect(side([])).toBe(1);
  expect(side(east)).toBe(moved);
  releaseSurfaceMarks();
  expect(side([])).toBe(1);
  // A natural wonder's badge counts too, once the player has explored its tile.
  const wonder = (explored: boolean) => {
    releaseSurfaceMarks();
    return side([], {}, { tiles: o.view.tiles.map((t, i) => i === 16 ? { ...t, explored, visible: explored, wonder: 'Uluru' } : t) });
  };
  expect(wonder(false)).toBe(1);
  expect(wonder(true)).not.toBe(1);
});

/** Two fights in the queue: unit 8 strikes Rome from the hex above at 1000, and unit 9 strikes something else at 4000. */
const queued = (fallen = false) => {
  const none = { volley: 0, stepMs: 400, total: 0, shots: [], clashes: [], deaths: [], captures: [], loots: [], intercepts: [], breaches: [], wallBars: new Map(), moves: new Map(), ghosts: new Map(), cueDelay: new Map(), hp: new Map() };
  const strike = (attacker: number, t: number) => ({ attacker, defender: null, from: { x: 0, y: 0 }, to: { x: 0, y: 0 }, t });
  const beat = (attacker: number, start: number, more: object = {}) => ({ start, lead: 400, plan: { ...none, clashes: [strike(attacker, 600)], ...more } });
  const deaths = fallen ? [{ unit: { id: 8, owner: 0, kind: 'Archer', pos: { q: 3, r: 1 }, military: true }, t: 660, seed: 1 }] : [];
  return { ...none, seat: 0, turn: 5, total: 6000, deaths: deaths.map((d) => ({ ...d, t: 1060 })), hp: new Map([['c1', [{ t: -Infinity, hp: 100 }, { t: 600, hp: 70 }]]]),
    queue: { start: 0, end: 5000, background: none, beats: [beat(8, 0, { deaths }), beat(9, 3000)] } } as unknown as CombatPlan;
};

it.each(['stands', 'falls'])('nearly clears the sign while a unit behind it is in its own fight, keeps the health bar, and comes back in steps (attacker %s)', (end) => {
  const o = rome(), plan = queued(end === 'falls'), siege = new Map([[1, 'now']]);
  const archer = [{ id: 8, owner: 0, pos: { q: 3, r: 1 }, kind: 'Archer', military: true, hp: 100, level: 1 }];
  let alpha = 1;
  const ctx = new Proxy(o.ctx, { set: (_, k, v) => { if (k === 'globalAlpha') alpha = v as number; return true; } });
  const frame = (t: number) => {
    const bar: number[] = [], alarm: number[] = [];
    vi.mocked(drawBanner).mockClear();
    vi.mocked(drawSiegeBar).mockImplementation((_c, _x, _y, _w, hp) => { bar.push(alpha, hp); });
    vi.mocked(drawSiegeRing).mockImplementation((...a) => { alarm.push(a[5]!); });
    vi.mocked(drawSiegeBadge).mockImplementation(() => { alarm.push(alpha); });
    const { bannerRects } = shot({ ...o, ctx, view: { ...o.view, units: end === 'stands' ? archer : [] } as unknown as PlayerView }, { siege, reducedMotion: false, fx: { plan, t }, modeledUnits: new Map() });
    return { plate: bannerRects[0]!, sign: vi.mocked(drawBanner).mock.lastCall![7]!, bar, alarm };
  };
  const rest = end === 'stands' ? BANNER_OVERLAP_ALPHA : 1, before = frame(0), blow = frame(1000);
  expect(before.sign).toBeCloseTo(rest);
  expect(blow.sign).toBeCloseTo(BANNER_FIGHT_ALPHA);
  // It keeps its place, and the city's health falls in plain sight.
  expect(blow.plate).toEqual(before.plate);
  expect([before.bar[1], ...blow.bar]).toEqual([100, BANNER_HEALTH_MIN_ALPHA, 70]);
  // The alarm ring of your city under attack clears with it, and ring and badge both come back.
  expect(before.alarm[0]).toBe(1);
  expect(blow.alarm[0]).toBeCloseTo(BANNER_FIGHT_ALPHA);
  expect(frame(4000).alarm).toEqual(before.alarm);
  // No jump on the way there or back, and nothing for a fight elsewhere.
  const signs = Array.from({ length: 300 }, (_, i) => frame(i * 16).sign);
  expect(Math.max(...signs.slice(1).map((s, i) => Math.abs(s - signs[i]!)))).toBeLessThan(0.1);
  expect(frame(4000).sign).toBeCloseTo(rest);
});

it('leaves the sign alone while the units behind it only watch', () => {
  const o = rome(), units = [{ id: 7, owner: 0, pos: { q: 3, r: 1 }, kind: 'Archer', military: true, hp: 100, level: 1 }];
  shot({ ...o, view: { ...o.view, units } as unknown as PlayerView }, { reducedMotion: false, fx: { plan: queued(), t: 1000 }, modeledUnits: new Map() });
  expect(vi.mocked(drawBanner).mock.lastCall![7]).toBe(BANNER_OVERLAP_ALPHA);
});

it.each([{ seat: 1 }, { turn: 4 }])('a sign does not give away a fight this view may not know of (plan of %o)', (whose) => {
  const o = rome(), units = [{ id: 8, owner: 0, pos: { q: 3, r: 1 }, kind: 'Archer', military: true, hp: 100, level: 1 }];
  shot({ ...o, view: { ...o.view, units } as unknown as PlayerView }, { reducedMotion: false, fx: { plan: { ...queued(), ...whose }, t: 1000 }, modeledUnits: new Map() });
  expect(vi.mocked(drawBanner).mock.lastCall![7]).toBe(BANNER_OVERLAP_ALPHA);
});

it('raises a sign off the middle of a worked tile behind the town, the same while seen and from memory', () => {
  const sign = (tile: number, land: object, city: object = {}) => {
    const o = rome({ owner: 1, ...city });
    const tiles = o.view.tiles.map((t, i) => i === tile ? { ...t, ...land } : t), view = { ...o.view, tiles } as PlayerView, modeledCities = new Set([tileIndex({ q: 2, r: 2 }, 6, 6)]);
    const { bannerRects } = shot({ ...o, view }, { modeledCities }), room = bannerReach(view.cities[0]!, { view, modeledCities }, o.cam.zoom, { cam: o.cam, w: 1000, h: 600 });
    const p = hexToPixel({ q: 3, r: 1 }, HEX_SIZE);
    return { box: bannerRects[0]!, room, farm: o.cam.table!.board.place(o.cam, 1000, 600, p.x, p.y).y };
  };
  const plain = sign(9, {}), farm = { improvement: { kind: 'Farm' } }, seen = sign(9, farm);
  expect(plain.farm).toBeGreaterThan(plain.box.y);
  expect(plain.farm).toBeLessThan(plain.box.y + plain.box.h);
  expect(seen.box.x).toBe(plain.box.x);
  expect(seen.box.y + seen.box.h).toBeLessThanOrEqual(seen.farm + 1);
  expect(plain.box.y - seen.box.y).toBeLessThan(plain.box.h);
  expect(seen.room.top - plain.room.top).toBeCloseTo(plain.box.y - seen.box.y, 0);
  expect(sign(9, { ...farm, visible: false })).toEqual(seen);
  // In front of the town, or two tiles away, it is in nobody's way.
  expect(sign(20, farm)).toEqual(plain);
  expect(sign(3, farm)).toEqual(plain);
});

it('never makes a sign jump off a worked tile as the view zooms or the tile passes under it', () => {
  const board = new Board(tableStandIn(6, 6, 0, () => 0, true)), town = { q: 2, r: 2 }, at = hexToPixel(town, HEX_SIZE);
  const tiles = Array.from({ length: 36 }, (_, i) => ({ improvement: i === tileIndex({ q: 3, r: 1 }, 6, 6) ? { kind: 'Farm' } : null }));
  const view = { width: 6, height: 6, tiles } as unknown as PlayerView;
  let raised = 0;
  for (const lean of [25, 45, 60]) for (const aside of [0, 60]) for (const above of [60, 100]) {
    let last: number | null = null;
    for (let zoom = 0.8; zoom < 4.8; zoom += 0.002) {
      const cam = { x: at.x, y: at.y, zoom, table: { board, lean, turn: 0 } };
      board.look(cam, 1000, 600);
      const p = board.place(cam, 1000, 600, at.x, at.y), up = offWorks({ x: p.x - 50 - aside, y: p.y - above, w: 100, h: 30 }, view, town, cam, 1000, 600);
      if (last !== null) expect(Math.abs(up - last), `${lean} ${aside} ${above} ${zoom}`).toBeLessThan(1);
      raised = Math.max(raised, last = up);
    }
  }
  expect(raised).toBeGreaterThan(20);
});
