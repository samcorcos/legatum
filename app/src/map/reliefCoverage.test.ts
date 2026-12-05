// Every mountain and hill hex still reads as its type now that both are drawn as relief (relief.ts). Mountains: the
// share of the hex's area under the relief's rock, as drawn (after the oblique lift), must stay high, with a solid
// centre band, so no grass valley shows through an impassable hex. Hills are shade laid over the ground, so a hill hex
// must carry visible shading across most of its area.
import { describe, expect, it } from 'vitest';
import { HEX_SIZE, centerX, centerY } from './grid';
import { buildRelief, type ReliefPatch } from './relief';
import type { Terrain } from '../types';

const W = 24;
const H = 20;
const at = (c: number, r: number) => r * W + c;

function patches(kind: Terrain, cells: number[][]): ReliefPatch[] {
  const set = new Set(cells.map(([c, r]) => at(c, r)));
  return buildRelief({ w: W, h: H, terrainAt: (i) => (set.has(i) ? kind : 'Grassland') });
}

/** Share of the hex's sample points (or those passing `keep`) where some patch has alpha of at least `min` in `chan`. */
function coverage(ps: ReliefPatch[], tile: number, chan: 'rgba' | 'rock', min: number, keep = (_dx: number, _dy: number) => true): number {
  const cx = centerX(tile, W), cy = centerY(tile, W);
  let hit = 0, n = 0;
  for (let dy = -HEX_SIZE; dy <= HEX_SIZE; dy += 2) for (let dx = -HEX_SIZE; dx <= HEX_SIZE; dx += 2) {
    // Inside the pointy-top hex.
    const ax = Math.abs(dx), ay = Math.abs(dy);
    if (ax > HEX_SIZE * 0.866 || ay > HEX_SIZE - ax * 0.577) continue;
    if (!keep(dx, dy)) continue;
    n++;
    const x = cx + dx, y = cy + dy;
    if (ps.some((p) => {
      const px = Math.floor((x - p.x0) * p.scale), py = Math.floor((y - p.y0) * p.scale);
      return px >= 0 && py >= 0 && px < p.w && py < p.h && p[chan][(py * p.w + px) * 4 + 3] >= min;
    })) hit++;
  }
  return hit / n;
}

const SHAPES = [
  [[8, 8]],
  [[8, 8], [9, 8]],
  [[8, 8], [9, 8], [9, 9]],
  [8, 9, 10, 11].map((c) => [c, 8]),
  [6, 7, 8, 9, 10, 11, 12].map((c) => [c, 8]),
  [8, 9, 10, 11].flatMap((c) => [[c, 8], [c, 9]]),
];

describe('relief coverage', () => {
  it('covers each mountain hex, including its centre band, in small groups and long ranges', () => {
    for (const cells of SHAPES) {
      const ps = patches('Mountains', cells);
      for (const [c, r] of cells) {
        const tile = at(c, r);
        expect(coverage(ps, tile, 'rock', 128), `tile ${tile} in ${cells.length}-tile group`).toBeGreaterThanOrEqual(0.8);
        expect(coverage(ps, tile, 'rock', 200, (dx, dy) => Math.abs(dx) <= HEX_SIZE * 0.45 && Math.abs(dy) <= HEX_SIZE * 0.3)).toBeGreaterThan(0.95);
      }
    }
  });

  it('shades most of each hill hex', () => {
    for (const cells of SHAPES) {
      const ps = patches('Hills', cells);
      for (const [c, r] of cells) expect(coverage(ps, at(c, r), 'rgba', 40), `hill ${c},${r} in ${cells.length}-tile group`).toBeGreaterThan(0.6);
    }
  });

  it('keeps a hill grassy beside a mountain range', () => {
    const mountains = [at(7, 7), at(8, 7), at(7, 8)];
    const hill = at(8, 8);
    const terrainAt = (i: number): Terrain => {
      if (mountains.includes(i)) return 'Mountains';
      return i === hill ? 'Hills' : 'Grassland';
    };
    const ps = buildRelief({ w: W, h: H, terrainAt });
    expect(coverage(ps, hill, 'rock', 70)).toBeLessThan(0.05);
    expect(coverage(ps, hill, 'rgba', 40)).toBeGreaterThan(0.6);
    for (const tile of mountains) expect(coverage(ps, tile, 'rock', 70)).toBeGreaterThan(0.8);
  });
});
