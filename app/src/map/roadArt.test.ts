import { afterEach, expect, it, vi } from 'vitest';
import { hexToPixel } from '../hex';
import type { PlayerView } from '../types';
import { drawRoads } from './roadArt';
import { HEX_SIZE } from './grid';

type Pt = [number, number];

class Path {
  points: Pt[] = [];
  moves: Pt[] = [];
  moveTo(x: number, y: number) {
    this.moves.push([x, y]);
    this.points.push([x, y]);
  }
  lineTo(x: number, y: number) { this.points.push([x, y]); }
  quadraticCurveTo(cx: number, cy: number, x: number, y: number) {
    const [a, b] = this.points[this.points.length - 1];
    for (let i = 1; i <= 12; i++) {
      const t = i / 12;
      this.points.push([
        (1 - t) ** 2 * a + 2 * (1 - t) * t * cx + t ** 2 * x,
        (1 - t) ** 2 * b + 2 * (1 - t) * t * cy + t ** 2 * y,
      ]);
    }
  }
}
afterEach(() => vi.unstubAllGlobals());

const tile = { road: 38, explored: true, visible: true };

it('keeps all six town approaches on their shared edges', () => {
  vi.stubGlobal('Path2D', Path);
  const view = { width: 1, cities: [{ pos: { q: 0, r: 0 } }], tiles: [{ ...tile, road: 63 }] } as unknown as PlayerView;
  const layers: { path: Path; width: number; paint: string }[] = [];
  const ctx = {
    save() {}, restore() {}, lineWidth: 0, strokeStyle: '',
    stroke(path: Path) { layers.push({ path, width: this.lineWidth, paint: this.strokeStyle }); },
  };
  const size = HEX_SIZE * 2.4;
  drawRoads(ctx as unknown as CanvasRenderingContext2D, view, h => hexToPixel(h, size), size, 1440, 900);
  expect(layers).toHaveLength(2);
  expect(layers[0].width).toBeCloseTo(size * 0.17);
  expect(layers[1].width).toBeCloseTo(size * 0.17 - 1.7);
  const path = layers[0].path;
  expect(layers[1].path).toBe(path);
  expect(path.moves).toHaveLength(6);
  for (let i = 0; i < 6; i++) {
    const [x, y] = path.points[2 * i + 1];
    expect(Math.hypot(x, y)).toBeCloseTo(size * Math.sqrt(3) / 2);
    expect(path.moves[i][0]).toBeCloseTo(x * 0.42);
    expect(path.moves[i][1]).toBeCloseTo(y * 0.42);
  }
});

it('joins the first two junction links and ends both visibility batches flush at the shared edge', () => {
  vi.stubGlobal('Path2D', Path);
  const view = {
    width: 2, cities: [], tiles: [{ ...tile, road: 7 }, { ...tile, road: 8, visible: false }],
  } as unknown as PlayerView;
  const layers: { path: Path; cap: string; join: string; alpha: number }[] = [];
  const ctx = {
    save() {}, restore() {}, lineCap: '', lineJoin: '', globalAlpha: 1,
    stroke(path: Path) {
      layers.push({ path, cap: this.lineCap, join: this.lineJoin, alpha: this.globalAlpha });
    },
  };
  drawRoads(ctx as unknown as CanvasRenderingContext2D, view, h => hexToPixel(h, HEX_SIZE),
    HEX_SIZE, 1000, 600);
  expect(layers.map(l => l.alpha)).toEqual([1, 1, 0.6, 0.6]);
  expect(layers.every(l => l.cap === 'butt' && l.join === 'round')).toBe(true);
  const seen = layers[0].path, remembered = layers[2].path;
  expect(seen.moves).toEqual([seen.points[0], [0, 0]]);
  expect(seen.points).toHaveLength(5);
  expect(seen.points[1]).toEqual([0, 0]);
  expect(remembered.points).toHaveLength(2);
  expect(remembered.points[0]).toEqual(seen.points[0]);
  expect(remembered.points[1][0]).toBeCloseTo(HEX_SIZE * Math.sqrt(3));
});
