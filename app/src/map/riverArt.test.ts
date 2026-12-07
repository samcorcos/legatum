import { describe, expect, it } from 'vitest';
import type { TileView } from '../types';
import { ATLAS } from './style';
import { buildRiverNetwork, changedRiverRects, drawRivers } from './riverArt';
import { centerY } from './grid';

function tile(terrain: TileView['terrain'], river = 0, explored = true): TileView {
  return {
    explored,
    visible: explored,
    terrain,
    ruin: false,
    owner: null,
    river: river || undefined,
  };
}

describe('riverArt', () => {
  it('returns null when no explored tile has a river', () => {
    const tiles = [tile('Plains', 0), tile('Grassland', 1, false)];
    expect(buildRiverNetwork({ width: 2, height: 1, tiles })).toBeNull();
  });

  it('builds tapered curves and coastal estuary for a river reaching Coast', () => {
    // 3x3 odd-r grid:
    // Row 0: Coast Coast Coast
    // Row 1: Plains Plains Plains  (edge between (0,1) and (1,1) is core dir 0 = E on (0,1), dir 3 = W on (1,1))
    // Row 2: Plains Plains Plains  (edge between (0,2) and (1,2) is core dir 0 = E on (0,2), dir 3 = W on (1,2))
    const tiles: TileView[] = [
      tile('Coast'), tile('Coast'), tile('Coast'),
      tile('Plains', 1 << 0), tile('Plains', 1 << 3), tile('Plains'),
      tile('Plains', 1 << 0), tile('Plains', 1 << 3), tile('Plains'),
    ];
    const net = buildRiverNetwork({ width: 3, height: 3, tiles });
    expect(net).not.toBeNull();
    expect(net!.curves.length).toBeGreaterThan(0);
    // At least one curve should be an estuary tongue joining the coastal water.
    expect(net!.curves.some((c) => c.estuary)).toBe(true);
    // Draw onto a stubbed 2D canvas context without throwing.
    const calls: string[] = [];
    const ctx = {
      save: () => calls.push('save'),
      restore: () => calls.push('restore'),
      beginPath: () => {},
      moveTo: () => {},
      lineTo: () => {},
      stroke: () => calls.push('stroke'),
      lineCap: 'butt',
      lineJoin: 'miter',
      lineWidth: 1,
      strokeStyle: '',
      globalAlpha: 1,
    } as unknown as CanvasRenderingContext2D;
    drawRivers(ctx, net, -200, -200, 600, 600, ATLAS, 1);
    expect(calls.filter((c) => c === 'stroke').length).toBeGreaterThan(0);
  });

  it('reports changed upstream river rects across chunk boundaries when a downstream mouth is revealed', () => {
    // Long 14-row river running north-south: rows 1..12 explored, row 0 Coast initially hidden.
    const w = 3;
    const h = 14;
    const makeTiles = (revealMouth: boolean): TileView[] => {
      const tiles: TileView[] = [];
      for (let r = 0; r < h; r++) {
        for (let c = 0; c < w; c++) {
          if (r === 0) {
            tiles.push(tile(revealMouth ? 'Coast' : null, 0, revealMouth));
          } else if (r <= 12 && c === 1) {
            // Continuous connected river running along the western edges (NW, W, SW) of column 1.
            tiles.push(tile('Plains', (1 << 2) | (1 << 3) | (1 << 4), true));
          } else {
            tiles.push(tile('Plains', 0, true));
          }
        }
      }
      return tiles;
    };

    const before = buildRiverNetwork({ width: w, height: h, tiles: makeTiles(false) });
    const after = buildRiverNetwork({ width: w, height: h, tiles: makeTiles(true) });
    expect(before).not.toBeNull();
    expect(after).not.toBeNull();

    // Unchanged network produces no invalidation rects.
    expect(changedRiverRects(before, before)).toEqual([]);

    // Revealing the distant mouth at row 0 propagates discharge upstream all the way to row 11+.
    const rects = changedRiverRects(before, after);
    expect(rects.length).toBeGreaterThan(0);
    const farUpstreamY = centerY(11 * w + 0, w);
    expect(rects.some(([, minY, , maxY]) => minY <= farUpstreamY && maxY >= farUpstreamY)).toBe(true);
  });
});
