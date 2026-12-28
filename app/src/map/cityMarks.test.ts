import { expect, it, vi } from 'vitest';
import { CITY_DROP, TerrainCache } from './terrain';
import { CITY_CANVAS, CITY_GROUND, CITY_WORLD, cityDrawScale, wallDrawScale } from './cityArt';
import cityScaleData from './cityScale.json';

it('stamps every town this seat knows, but one held by a replay', () => {
  const paint = vi.fn();
  const cache = Object.assign(Object.create(TerrainCache.prototype), {
    w: 6, h: 1, chunks: new Map(), under: [], hold: {towns: new Set([4])},
    tiles: Array.from({length: 6}, (_, i) => ({explored: i !== 5, visible: i !== 3 && i !== 5})),
    cityAt: new Map([0,1,2,3,4,5].map(i => [i, {id:i}])),
    drawTown: paint,
  }) as TerrainCache;
  const g = {save() {}, restore() {}, translate() {}, scale() {}, setTransform() {}} as unknown as CanvasRenderingContext2D;
  cache.stampTowns(g, {x: 124, y: 0, zoom: 2}, 1000, 600, 2, () => true);
  expect(paint.mock.calls.map(c => c[1])).toEqual([0,1,2,3]);
});

it('encloses the whole largest wall canvas including placement and far-mark offsets', () => {
  const largest = Math.max(1, ...Object.keys(cityScaleData.sprites).map(cityDrawScale));
  const span = CITY_WORLD * wallDrawScale(largest) * CITY_GROUND.middle / CITY_CANVAS;
  expect(span + 14 + CITY_DROP).toBeLessThan(128);
});

it.each([0.4, 1, 1.645, 2.4, 5.5])('skips only fully offscreen painted stamps at %sx', zoom => {
  const paint = vi.fn();
  const cache = Object.assign(Object.create(TerrainCache.prototype), {
    w: 1, h: 1, chunks: new Map(), under: [], hold: {towns:new Set()}, cityAt:new Map([[0, {id:1}]]),
    tiles:[{explored:true,visible:true}], drawTown:paint,
  }) as TerrainCache;
  const w = 1000, h = 600;
  const stamp = (x:number,y:number,dpr:number,mask:boolean) => {
    const g = {save() {}, restore() {}, translate() {}, scale() {}, setTransform() {},
      globalCompositeOperation:mask ? 'destination-out' : 'source-over'} as unknown as CanvasRenderingContext2D;
    const cam = {x:(w/2-x)/zoom,y:(h/2-y)/zoom,zoom};
    paint.mockClear();
    cache.stampTowns(g,cam,w,h,dpr,()=>true);
    return paint.mock.calls.length;
  };
  for (const mask of [true,false]) for (const dpr of [1,2]) {
    for (const [distance, expected] of [[128*zoom + 1,1],[128*zoom + 3,0]]) {
      expect(stamp(-distance,h/2,dpr,mask)).toBe(expected);
      expect(stamp(w+distance,h/2,dpr,mask)).toBe(expected);
      expect(stamp(w/2,-distance,dpr,mask)).toBe(expected);
      expect(stamp(w/2,h+distance,dpr,mask)).toBe(expected);
    }
  }
});
