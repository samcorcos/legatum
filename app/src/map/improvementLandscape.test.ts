import { describe, expect, it, vi } from 'vitest';
import { drawImprovementLandscape, drawIrrigationCanals, shouldBridgeCanal } from './improvementLandscape';
import { neighborIndex } from './grid';
import type { PlayerView, TileView } from '../types';

function makeTile(overrides: Partial<TileView> = {}): TileView {
  return {
    explored: true,
    visible: true,
    terrain: 'Grassland',
    ruin: false,
    owner: 0,
    ...overrides,
  };
}

function makeView(width: number, height: number, tiles?: TileView[]): PlayerView {
  return {
    width,
    height,
    tiles: tiles ?? Array.from({ length: width * height }, () => makeTile()),
    cities: [],
    units: [],
  } as unknown as PlayerView;
}

function mockCtx() {
  const calls: string[] = [];
  const grad = { addColorStop: vi.fn() };
  const ctx = {
    save: vi.fn(() => calls.push('save')),
    restore: vi.fn(() => calls.push('restore')),
    setTransform: vi.fn(),
    translate: vi.fn(),
    rotate: vi.fn(),
    beginPath: vi.fn(),
    closePath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    quadraticCurveTo: vi.fn(),
    arc: vi.fn(),
    ellipse: vi.fn(),
    clip: vi.fn(),
    fill: vi.fn(() => calls.push('fill')),
    stroke: vi.fn(() => calls.push('stroke')),
    fillRect: vi.fn(() => calls.push('fillRect')),
    strokeRect: vi.fn(() => calls.push('strokeRect')),
    createRadialGradient: vi.fn(() => grad),
    globalAlpha: 1,
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
  } as unknown as CanvasRenderingContext2D;
  return { ctx, calls };
}

describe('improvementLandscape', () => {
  it('bridges irrigation canals to Coast/Ocean and prunes 3-tile triangles', () => {
    const view = makeView(6, 6);
    const center = 2 * 6 + 2; // (2, 2)
    const east = neighborIndex(center, 0, 6, 6);
    const se = neighborIndex(center, 1, 6, 6);
    const west = neighborIndex(center, 3, 6, 6);

    view.tiles[center].improvement = { kind: 'Farm', upgraded: true };
    view.tiles[east].improvement = { kind: 'Farm', upgraded: true };
    view.tiles[se].improvement = { kind: 'Farm', upgraded: true };
    view.tiles[west].terrain = 'Coast';

    // Always connects to adjacent explored Coast water.
    expect(shouldBridgeCanal(view, center, 3)).toBe(true);

    // Triangle (center, east, se) must have at most 2 of its 3 edges bridged (no spiderweb cycle).
    const eCenterEast = shouldBridgeCanal(view, center, 0);
    const eCenterSe = shouldBridgeCanal(view, center, 1);
    const eEastSw = shouldBridgeCanal(view, east, 2); // east -> se
    const bridgedCount = [eCenterEast, eCenterSe, eEastSw].filter(Boolean).length;
    expect(bridgedCount).toBe(2);
  });

  it('never bridges canals to pillaged, un-upgraded, or unexplored tiles', () => {
    const view = makeView(5, 5);
    const center = 2 * 5 + 2;
    const e0 = neighborIndex(center, 0, 5, 5);
    const e1 = neighborIndex(center, 1, 5, 5);
    const e2 = neighborIndex(center, 2, 5, 5);

    view.tiles[center].improvement = { kind: 'Farm', upgraded: true };
    view.tiles[e0].improvement = { kind: 'Farm', upgraded: false };
    view.tiles[e1].improvement = { kind: 'Farm', upgraded: true, pillaged: true };
    view.tiles[e2] = makeTile({ explored: false, terrain: 'Coast' });

    expect(shouldBridgeCanal(view, center, 0)).toBe(false);
    expect(shouldBridgeCanal(view, center, 1)).toBe(false);
    expect(shouldBridgeCanal(view, center, 2)).toBe(false);
  });

  it('draws contiguous landscape and irrigation canals at zoomed-out scale (r >= 7) and skips r < 7', () => {
    const view = makeView(5, 5);
    view.tiles[12].improvement = { kind: 'Farm', upgraded: true };
    view.tiles[13].improvement = { kind: 'Pasture', upgraded: true };
    view.tiles[7].improvement = { kind: 'LumberMill', upgraded: false };
    view.tiles[7].terrain = 'Forest';
    view.tiles[8].improvement = { kind: 'Mine', upgraded: true };
    view.tiles[8].terrain = 'Hills';

    const farSkip = mockCtx();
    drawImprovementLandscape(farSkip.ctx, view, { x: 100, y: 100, zoom: 0.1 }, 800, 600, 1);
    drawIrrigationCanals(farSkip.ctx, view, { x: 100, y: 100, zoom: 0.1 }, 800, 600, 1);
    expect(farSkip.calls.length).toBe(0);

    const strategic = mockCtx();
    drawImprovementLandscape(strategic.ctx, view, { x: 120, y: 120, zoom: 0.35 }, 800, 600, 1);
    drawIrrigationCanals(strategic.ctx, view, { x: 120, y: 120, zoom: 0.35 }, 800, 600, 1);
    expect(strategic.calls).toContain('fillRect');
    expect(strategic.calls).toContain('stroke');
  });

  it('skips pillaged and unexplored tiles in landscape ground pass', () => {
    const view = makeView(4, 4);
    view.tiles[5].improvement = { kind: 'Farm', upgraded: false, pillaged: true };
    view.tiles[6] = makeTile({ explored: false, improvement: { kind: 'Mine', upgraded: false } });

    const m = mockCtx();
    drawImprovementLandscape(m.ctx, view, { x: 80, y: 80, zoom: 1.0 }, 800, 600, 1);
    expect(m.calls).not.toContain('fillRect');
    expect(m.calls).not.toContain('fill');
  });
});
