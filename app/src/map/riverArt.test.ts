import { describe, expect, it } from 'vitest';
import type { TileView } from '../types';
import { ATLAS } from './style';
import { buildRiverNetwork, drawRivers } from './riverArt';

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
});
