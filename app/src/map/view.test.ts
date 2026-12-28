import { describe, expect, it } from 'vitest';
import { hexToPixel, hexAt } from '../hex';
import { HEX_SIZE } from './grid';
import { tableStandIn } from './tableStandIn';
import { Board, groundInView, hexOnScreen, hexUnder, layFlat, panned, screenToWorld, worldToScreen, zoomed, type Camera } from './view';

const size = { w: 1440, h: 900 }, { w, h } = size, W = 60, H = 40;
const middle = hexToPixel(hexAt(20 * W + 30, W), HEX_SIZE);
const STANCES = [90, 70, 50, 35, 20].flatMap((lean) => [0, 30, 137, 270].map((turn) => ({ lean, turn })));
const at = (lean: number, turn: number, zoom = 1.1, hills = 14): Camera => ({ ...middle, zoom, table: { lean, turn, board: new Board(tableStandIn(W, H, hills)) } });
const inside = (p: { x: number; y: number }, m = 0) => p.x > m && p.y > m && p.x < w - m && p.y < h - m;

describe('the flat map', () => {
  const cam: Camera = { x: 812.25, y: 431.5, zoom: 0.87 };
  it('gives the sums it always gave', () => {
    const s = worldToScreen(cam, w, h, 700.5, 500.25);
    expect(s).toEqual({ x: (700.5 - cam.x) * cam.zoom + w / 2, y: (500.25 - cam.y) * cam.zoom + h / 2 });
    expect(screenToWorld(cam, w, h, 100, 200)).toEqual({ x: (100 - w / 2) / cam.zoom + cam.x, y: (200 - h / 2) / cam.zoom + cam.y });
    expect(panned(cam, size, { x: 10, y: 20 }, { x: 47, y: 3 })).toEqual({ x: cam.x - (47 - 10) / cam.zoom, y: cam.y - (3 - 20) / cam.zoom });
  });
});

describe('the 3D table', () => {
  it('picks the hex a mark stands on, in every stance', () => {
    let checked = 0;
    for (const { lean, turn } of STANCES) {
      // No hill hides a hex's middle from its own neighbour here: line of sight is the renderer's to test.
      const cam = at(lean, turn, 1.1, lean <= 20 ? 0 : 6);
      for (let i = 0; i < W * H; i += 7) {
        const hex = hexAt(i, W), p = hexOnScreen(cam, w, h, hex);
        if (!inside(p)) continue;
        expect(hexUnder(cam, w, h, p.x, p.y), `${lean}/${turn} ${hex.q},${hex.r}`).toEqual(hex);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(400);
  });
  it('keeps the ground under the pointer while it pans and zooms', () => {
    for (const { lean, turn } of STANCES) {
      const cam = at(lean, turn, 1.1, 0), from = { x: 420, y: 610 }, to = { x: 900, y: 380 };
      const ground = screenToWorld(cam, w, h, from.x, from.y);
      const moved = worldToScreen({ ...cam, ...panned(cam, size, from, to) }, w, h, ground.x, ground.y);
      expect(moved.x).toBeCloseTo(to.x, 3); expect(moved.y).toBeCloseTo(to.y, 3);
      const closer = worldToScreen({ ...cam, zoom: 1.9, ...zoomed(cam, size, from, from, 1.9) }, w, h, ground.x, ground.y);
      expect(closer.x).toBeCloseTo(from.x, 3); expect(closer.y).toBeCloseTo(from.y, 3);
    }
  });
  it('goes on no further than the horizon', () => {
    const cam = at(20, 0, 1.1, 0);
    for (const p of [...groundInView(cam, size), screenToWorld(cam, w, h, 700, -4000)]) {
      expect(Number.isFinite(p.x) && Number.isFinite(p.y)).toBe(true);
      expect(Math.hypot(p.x - cam.x, p.y - cam.y)).toBeLessThan(60_000);
    }
    expect(hexUnder(cam, w, h, 700, -4000)).toEqual({ q: -9999, r: -9999 });
  });
  it('leaves a pointer at rest on its hex while the renderer works on land not yet shown', () => {
    const renderer = tableStandIn(W, H), board = new Board(renderer), cam: Camera = { ...middle, zoom: 1, table: { lean: 50, turn: 0, board } };
    const over = hexUnder(cam, w, h, 700, 500);
    renderer.pick = () => [middle.x + 300, middle.y, 0];
    board.waiting = true;
    expect(hexUnder(cam, w, h, 700, 500)).toEqual(over);
    expect(hexUnder(cam, w, h, 720, 500)).not.toEqual(over);
    board.waiting = false;
    expect(hexUnder(cam, w, h, 700, 500)).not.toEqual(over);
  });
  it('asks the renderer for a view once, and sets it back before a pick', () => {
    const renderer = tableStandIn(W, H), board = new Board(renderer);
    const cam: Camera = { ...middle, zoom: 1, table: { lean: 50, turn: 0, board } }, other = { ...cam, zoom: 2 };
    for (let i = 0; i < 50; i++) { worldToScreen(cam, w, h, i, i); worldToScreen(other, w, h, i, i); }
    expect(renderer.views).toBe(2);
    hexUnder(cam, w, h, 5, 5);
    expect(renderer.last[2]).toBe(1);
  });
  it('lays a circle on the ground as the ground lies', () => {
    const cam = at(50, 0, 1, 0), at0 = worldToScreen(cam, w, h, cam.x, cam.y);
    let m: number[] = [];
    layFlat({ transform: (...v: number[]) => { m = v; } } as unknown as CanvasRenderingContext2D, cam, w, h, cam.x, cam.y);
    const put = (x: number, y: number) => ({ x: m[0] * x + m[2] * y + m[4], y: m[1] * x + m[3] * y + m[5] });
    expect(put(at0.x, at0.y).x).toBeCloseTo(at0.x); expect(put(at0.x, at0.y).y).toBeCloseTo(at0.y);
    expect(put(at0.x + 10, at0.y).x - at0.x).toBeCloseTo(10, 1);
    expect(put(at0.x, at0.y + 10).y - at0.y).toBeCloseTo(10 * Math.sin(50 * Math.PI / 180), 1);
  });
});
