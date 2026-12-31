import { describe, expect, it } from 'vitest';
import { farZoom, kept, knownLand, nearZoom, PANEL_W, risen, shareAt, STAGES, turned } from './empire';
import { at, boardStages } from './empireStages';
import { SETTLE_RATE, Zooming } from './tableMotion';
import type { PlayerView } from '../types';

const FAR = 0.42, size = { w: 1440, h: 900 };
// A made-up land of 40 by 30 hexes, all of it known.
const view = { width: 40, height: 30, me: 0, cities: [], units: [], players: [], diplomacy: [], landmarks: [], finished: true, tiles: Array.from({ length: 1200 }, () => ({ explored: true })) } as unknown as PlayerView;

describe('the way from the 3D map to the Empire map', () => {
  it('is the 3D map as the player keeps it until it begins, and straight down at the end', () => {
    const base = { lean: 50, turn: 30 };
    expect(shareAt(1, FAR)).toBe(0);
    expect(shareAt(nearZoom(FAR), FAR)).toBe(0);
    expect(shareAt(FAR, FAR)).toBe(1);
    // In a small window the same land fits farther out, and the change begins farther out with it.
    expect(shareAt(0.4, 0.2)).toBe(0);
    expect(shareAt(0.2, 0.2)).toBe(1);
    expect(shareAt(FAR / 2, FAR)).toBe(1);
    expect(risen(base, 0)).toBe(base);
    expect(risen(base, 1)).toEqual({ lean: 90, turn: 30 });
    expect(boardStages(0)).toEqual([0, 0, 0, 0]);
    expect(boardStages(1)).toEqual([1, 1, 1, 1]);
  });

  it('never jumps: no stage moves far in one small step, and none turns back', () => {
    for (const name of Object.keys(STAGES) as (keyof typeof STAGES)[]) {
      for (let i = 1; i <= 400; i++) {
        const step = at(i / 400, name) - at((i - 1) / 400, name);
        expect(step).toBeGreaterThanOrEqual(0);
        expect(step).toBeLessThan(0.03);
      }
    }
  });

  it('brings the land to the open map only on the way out, evenly, and ends where it all shows', () => {
    const home = { x: 1000, y: 800 }, off = { x: 3000, y: 800 }, from = 0.2;
    expect(kept(off, home, view, size, 0.2, from)).toBe(off);
    expect(kept(off, home, view, size, 0.1, from)).toBe(off);
    let last = off.x, most = 0;
    for (let e = 0.2; e <= 1.0001; e += 0.01) {
      const { x } = kept(off, home, view, size, Math.min(1, e), from);
      expect(x).toBeLessThanOrEqual(last);
      most = Math.max(most, last - x);
      last = x;
    }
    expect(most).toBeLessThan(45);
    expect(last - home.x).toBeLessThan((size.w - PANEL_W) / FAR / 2);
    expect(kept(home, home, view, size, 1, from)).toEqual(home);
  });

  it('takes the press of a button softly at both ends, and can be caught on the way', () => {
    const way = new Zooming(1, { x: 0, y: 0, z: 0 }, { x: 0, y: 0 }, 0).cross(FAR, 1000), log = (t: number) => Math.log(way.step(t));
    const first = -log(17), middle = log(500) - log(517), last = log(983) - log(1000);
    expect(middle).toBeGreaterThan(8 * first);
    expect(middle).toBeGreaterThan(8 * last);
    expect(way.step(1000)).toBe(FAR);
  });

  it('goes softly to the nearer end from wherever it was let go, and never past it', () => {
    const way = new Zooming(0.5, { x: 0, y: 0, z: 0 }, { x: 0, y: 0 }, 0).ease(FAR, SETTLE_RATE);
    let zoom = 0.5, frames = 0;
    while (zoom !== FAR && frames < 200) {
      const next = way.step(++frames * 1000 / 60);
      expect(next).toBeLessThanOrEqual(zoom);
      expect(next).toBeGreaterThanOrEqual(FAR);
      expect(zoom - next).toBeLessThan(0.012);
      zoom = next;
    }
    expect(zoom).toBe(FAR);
    expect(frames).toBeLessThan(120);
  });

  it('fits the known land however the map is turned', () => {
    // A long strip: turned a quarter, its length must fit the height of the window.
    const strip = { ...view, tiles: view.tiles.map((_, i) => ({ explored: Math.floor(i / 40) >= 12 && Math.floor(i / 40) < 18 })), finished: false } as unknown as PlayerView;
    const north = farZoom(strip, size), east = farZoom(strip, size, 90), land = knownLand(strip), across = knownLand(strip, 90);
    expect(east).toBeLessThan(north);
    expect(across.w).toBeCloseTo(land.h);
    expect(across.h).toBeCloseTo(land.w);
    for (const turn of [0, 35, 90, 200]) {
      const l = knownLand(strip, turn), far = farZoom(strip, size, turn);
      expect([l.w * far <= size.w - PANEL_W, l.h * far <= size.h]).toEqual([true, true]);
      expect(l.x).toBeCloseTo(land.x, -2);
      expect(turned(turned({ x: 3, y: 4 }, turn), -turn).x).toBeCloseTo(3);
    }
  });
});
