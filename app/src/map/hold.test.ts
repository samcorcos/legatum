import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel, pixelToHex, tileIndex } from '../hex';
import type { PlayerView } from '../types';
import { HEX_SIZE } from './grid';
import { type Held, holding } from './hold';
import { airLabelLayout, airRings } from './airOverlay';
import { drawLens } from './drawLens';
import { drawResourceIcons } from './resourceIcons';
import { tableStandIn } from './tableStandIn';
import { Board, type Camera, screenToWorld, worldToScreen } from './view';
import { drawYieldIcons } from './yieldIcons';

vi.mock('../icons', async (original) => ({ ...await original<object>(), resourceArtSprite: () => ({ width: 32, height: 32 }), tintedIcon: () => ({ width: 16, height: 16 }) }));
afterEach(() => vi.unstubAllGlobals());
const cover = { x: 380, y: 200, w: 40, h: 100 };

it('a place is kept while the view moves, grows with the hexes, and is chosen again at rest', () => {
  const places = new Map<string, Held>(), scaled = (at: number, by: number) => at * by;
  const at = (moves: boolean, r: number, place: number, mark = 'a', tile = 1) => holding(places, mark, moves)(tile, r, () => place, scaled);
  expect(at(false, 50, 10)).toBe(10);
  expect(at(true, 50, 20)).toBe(10);
  expect(at(true, 100, 20)).toBe(20);
  // Kept from the size it was chosen at, so that a long zoom does not add up.
  expect(at(true, 50, 99)).toBe(10);
  expect(at(true, 50, 7, 'b')).toBe(7);
  expect(at(true, 50, 8, 'a', 2)).toBe(8);
  expect(at(false, 50, 30)).toBe(30);
  expect(at(true, 50, 40)).toBe(30);
});

it('a resource stays on its spot while a piece passes over it, and makes way once the view rests', () => {
  const images: number[][] = [];
  const ctx = new Proxy({} as Record<PropertyKey, unknown>, { get: (t, k) => t[k] ?? ((...a: number[]) => { if (k === 'drawImage') images.push(a.slice(1, 3)); }), set: (t, k, v) => { t[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
  const tiles = [{ explored: true, visible: true, terrain: 'Grassland', resource: 'Wheat', owner: null }];
  const view = { me: 0, width: 1, height: 1, tiles, units: [], cities: [], players: [] } as unknown as PlayerView, places = new Map<string, Held>();
  const at = (over: boolean, moves: boolean) => {
    images.length = 0;
    drawResourceIcons(ctx, view, { x: 0, y: 0, zoom: 1.25 }, 800, 600, 1, 'atlas', [], [], undefined, over ? [cover] : [], holding(places, 'resource', moves));
    return images.at(-1);
  };
  const start = at(false, true);
  expect(start).toBeDefined();
  expect(at(true, true)).toEqual(start);
  const aside = at(true, false);
  expect(aside).not.toEqual(start);
  expect(at(false, true)).toEqual(aside);
});

it('yield icons keep their place while the view moves, grow with the hexes, and make way at rest', () => {
  const at: number[][] = [], tile = { index: 0, yields: [{ kind: 'food' as const, value: 1 }], faded: false }, places = new Map<string, Held>();
  const ctx = new Proxy({} as Record<PropertyKey, unknown>, { get: (t, k) => t[k] ?? ((...a: number[]) => { if (k === 'drawImage') at.push([a[1]! + a[3]! / 2 - 400, a[2]! + a[4]! / 2 - 300]); }), set: (t, k, v) => { t[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
  vi.stubGlobal('document', { createElement: () => ({ width: 0, height: 0, getContext: () => new Proxy({}, { get: () => () => {}, set: () => true }) }) });
  const icon = (zoom: number, over: boolean, moves: boolean) => {
    at.length = 0;
    drawYieldIcons(ctx, [tile], { x: hexToPixel({ q: 0, r: 0 }, HEX_SIZE).x, y: hexToPixel({ q: 0, r: 0 }, HEX_SIZE).y, zoom }, 800, 600, 1, 1, 'atlas', false, over ? [{ x: 390, y: 300, w: 60, h: 60 }] : [], holding(places, 'yields', moves));
    return at.at(-1);
  };
  const start = icon(1.25, false, true)!;
  expect(start).toBeDefined();
  expect(icon(1.25, true, true)).toEqual(start);
  const larger = icon(1.5, true, true)!;
  expect(larger[1]).toBeGreaterThan(start[1]!); expect(larger[1]).toBeLessThan(start[1]! * 1.4);
  const aside = icon(1.25, true, false);
  expect(aside).not.toEqual(start);
  expect(icon(1.25, false, true)).toEqual(aside);
});

it('a recommended site keeps its badge in one place on the 3D table while the view moves past a plate', () => {
  const at: { x: number; y: number }[] = [], places = new Map<string, Held>(), plate = { x: 360, y: 254, w: 80, h: 20 }, middle = hexToPixel({ q: 0, r: 0 }, HEX_SIZE);
  const ctx = new Proxy({} as Record<PropertyKey, unknown>, { get: (t, k) => t[k] ?? ((...a: number[]) => { if (k === 'fillRect') at.push({ x: a[0]! + a[2]! / 2, y: a[1]! + a[3]! / 2 }); }), set: (t, k, v) => { t[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
  const badge = (step: number, over: boolean, moves: boolean) => {
    at.length = 0;
    drawLens(ctx, [{ index: 0, band: 'Great', rank: 1, faded: false }], { x: middle.x - step / 1.25, y: middle.y, zoom: 1.25 }, 800, 600, 1, 1, 'atlas', 'labels', new Map(), over ? [plate] : [], () => 0, { hold: holding(places, 'site', moves) });
    return at[0] && { x: at[0].x - step, y: at[0].y };
  };
  // It comes into view in mid-movement, already with a place.
  const start = badge(-1, false, true)!;
  for (const [step, over] of [[0, true], [1, false], [2, true]] as const) {
    const now = badge(step, over, true)!;
    expect(now.x).toBeCloseTo(start.x); expect(now.y).toBeCloseTo(start.y);
  }
  const rests = badge(2, true, false)!;
  expect(Math.abs(rests.y - start.y)).toBeGreaterThan(10);
  expect(badge(3, false, true)!.y).toBeCloseTo(rests.y);
});

it("a bomber's range label keeps its bearing on the ring while a plate passes, and makes way at rest", () => {
  const places = new Map<string, Held>(), board = new Board(tableStandIn(36, 36, 0)), center = { q: 12, r: 12 };
  const label = (pan: number, plate: number | null, moves: boolean) => {
    const cam: Camera = { ...hexToPixel(center, HEX_SIZE), zoom: 0.8, table: { lean: 45, turn: 0, board } };
    cam.x += pan;
    board.look(cam, 1000, 600);
    const [at] = airLabelLayout({ center, rings: airRings(['Bomber']), candidates: [], pickKind: null, hover: null }, (x, y) => worldToScreen(cam, 1000, 600, x, y), (text) => 6 * text.length, { w: 1000, h: 600 }, plate === null ? [] : [{ x: 612, y: plate, w: 120, h: 28 }], holding(places, 'air', moves));
    return { x: at!.x, y: at!.y };
  };
  const start = label(0, 28, true);
  expect(label(0, 89, true)).toEqual(start);
  expect(label(0, 160, true)).toEqual(start);
  const panned = label(20, 89, true);
  expect(start.x - panned.x).toBeGreaterThan(8); expect(start.x - panned.x).toBeLessThan(24);
  const rests = label(0, 89, false);
  expect(Math.abs(rests.x - start.x)).toBeGreaterThan(50);
  expect(label(0, null, true)).toEqual(rests);
  // Far off to the side it waits at the edge of the screen.
  expect(label(2000, null, true).x).toBeGreaterThan(0);
});

it('a resource stays on its own tile as the tile goes up the 3D map and grows small', () => {
  const images: number[][] = [];
  const ctx = new Proxy({} as Record<PropertyKey, unknown>, { get: (t, k) => t[k] ?? ((...a: number[]) => { if (k === 'drawImage') images.push(a.slice(1, 5)); }), set: (t, k, v) => { t[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
  const w = 1000, h = 600, tiles = Array.from({ length: 36 }, (_, i) => ({ explored: true, visible: true, terrain: 'Hills', resource: i === 14 ? 'Stone' : null, improvement: i === 14 ? { kind: 'Quarry' } : null, owner: null }));
  const view = { me: 0, width: 6, height: 6, tiles, units: [], cities: [], players: [] } as unknown as PlayerView, board = new Board(tableStandIn(6, 6, 0, () => 0, true));
  const at = hexToPixel({ q: 1, r: 2 }, HEX_SIZE), everywhere = { x: 0, y: 0, w, h };
  for (const zoom of [1.25, 2.4, 4.8]) for (const covers of [[], [everywhere]]) for (const pieces of [[], [{ x: 0, y: 0, w: 510, h }]]) {
    const places = new Map<string, Held>();
    // Chosen with the tile in the middle, and held while the view moves down.
    for (const down of [0, 0.4, 0.8]) {
      const cam: Camera = { x: at.x, y: at.y + down * h / 2 / zoom, zoom, table: { board, lean: 50, turn: 0 } };
      board.look(cam, w, h);
      images.length = 0;
      drawResourceIcons(ctx, view, cam, w, h, 1, 'atlas', covers, [], new Map([[14, { x: 0, y: -21, reach: 17 }]]), pieces, holding(places, 'resource', down > 0));
      const [x, y, side] = images.at(-1)!, r = side! / 2, on = (dx: number, dy: number) => { const p = screenToWorld(cam, w, h, x! + r + dx, y! + r + dy); return tileIndex(pixelToHex(p.x, p.y, HEX_SIZE), 6, 6); };
      const label = `${zoom} ${covers.length} ${pieces.length} ${down}`;
      expect(on(0, 0), label).toBe(14);
      const rim = Array.from({ length: 16 }, (_, k) => on(r * Math.cos(k * Math.PI / 8), r * Math.sin(k * Math.PI / 8)));
      if (zoom > 2) expect(new Set(rim), label).toEqual(new Set([14]));
    }
  }
});
