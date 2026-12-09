import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { LEVELS, TerrainCache } from './terrain';
import { MAP_STYLES } from './style';
import type { PlayerView } from '../types';

interface FakeCtx {
  canvas: FakeCanvas;
  alpha: number;
  lost: boolean;
  isContextLost: () => boolean;
  getImageData: (x: number, y: number, w: number, h: number) => { data: Uint8ClampedArray };
  putImageData: () => void;
  createImageData: (w: number, h: number) => { data: Uint8ClampedArray; width: number; height: number };
  createPattern: () => { setTransform: () => void };
  setTransform: () => void;
  clearRect: () => void;
  fillRect: () => void;
  beginPath: () => void;
  moveTo: () => void;
  lineTo: () => void;
  quadraticCurveTo: () => void;
  closePath: () => void;
  fill: () => void;
  stroke: () => void;
  save: () => void;
  restore: () => void;
  rect: () => void;
  clip: () => void;
  drawImage: () => void;
  globalAlpha: number;
  globalCompositeOperation: string;
  fillStyle: unknown;
  strokeStyle: unknown;
  lineWidth: number;
  lineCap: string;
  lineJoin: string;
  imageSmoothingEnabled: boolean;
  filter: string;
}

class FakeCanvas {
  width: number;
  height: number;
  readonly ctx: FakeCtx;

  constructor(w: number, h: number) {
    this.width = w;
    this.height = h;
    this.ctx = {
      canvas: this,
      alpha: 255,
      lost: false,
      isContextLost: () => this.ctx.lost,
      getImageData: (_x, _y, width, height) => {
        const data = new Uint8ClampedArray(width * height * 4);
        for (let i = 3; i < data.length; i += 4) data[i] = this.ctx.alpha;
        return { data };
      },
      putImageData: () => {},
      createImageData: (width, height) => ({ data: new Uint8ClampedArray(width * height * 4), width, height }),
      createPattern: () => ({ setTransform: () => {} }),
      setTransform: () => {},
      clearRect: () => {},
      fillRect: () => {},
      beginPath: () => {},
      moveTo: () => {},
      lineTo: () => {},
      quadraticCurveTo: () => {},
      closePath: () => {},
      fill: () => {},
      stroke: () => {},
      save: () => {},
      restore: () => {},
      rect: () => {},
      clip: () => {},
      drawImage: () => {},
      globalAlpha: 1,
      globalCompositeOperation: 'source-over',
      fillStyle: '#000',
      strokeStyle: '#000',
      lineWidth: 1,
      lineCap: 'butt',
      lineJoin: 'miter',
      imageSmoothingEnabled: true,
      filter: 'none',
    };
  }

  getContext() {
    return this.ctx;
  }
}

function minimalView(): PlayerView {
  const width = 4;
  const height = 4;
  const tiles = Array.from({ length: width * height }, () => ({
    explored: true,
    visible: true,
    terrain: 'Grassland' as const,
    owner: null,
    resource: null,
    improvement: null,
    road: false,
    riverEdges: 0,
    ruins: false,
    landmark: null,
    wonder: null,
    yields: { food: 2, prod: 0, gold: 0, sci: 0 },
  }));
  return {
    width,
    height,
    me: 0,
    turn: 1,
    tiles,
    cities: [],
    units: [],
    players: [{ id: 0, name: 'Test', alive: true, era: 'Ancient', score: 0 }],
    rivers: [],
  } as unknown as PlayerView;
}

describe('TerrainCache backing-store recovery', () => {
  const origOffscreen = globalThis.OffscreenCanvas;
  const origDOMMatrix = globalThis.DOMMatrix;

  beforeEach(() => {
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = FakeCanvas;
    if (typeof globalThis.DOMMatrix === 'undefined') {
      (globalThis as unknown as { DOMMatrix: unknown }).DOMMatrix = class FakeDOMMatrix {
        scale() { return this; }
      };
    }
  });

  afterEach(() => {
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = origOffscreen;
    (globalThis as unknown as { DOMMatrix: unknown }).DOMMatrix = origDOMMatrix;
  });

  it('drops blank and context-lost chunks across all cached levels including STANDIN, keeping healthy ones', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const chunks = (cache as unknown as {
      chunks: Map<string, { canvas: FakeCanvas; level: number; cx: number; cy: number; stale: boolean; used: number; awaits: null; byArt: boolean }>;
    }).chunks;

    const healthy = new FakeCanvas(512, 512);
    const blankView = new FakeCanvas(512, 512);
    blankView.ctx.alpha = 0;
    const lostStandIn = new FakeCanvas(512, 512);
    lostStandIn.ctx.lost = true;

    chunks.set('4:0:0', { canvas: healthy, level: 4, cx: 0, cy: 0, stale: false, used: 1, awaits: null, byArt: false });
    chunks.set('4:1:0', { canvas: blankView, level: 4, cx: 1, cy: 0, stale: false, used: 1, awaits: null, byArt: false });
    chunks.set(`${LEVELS.length}:0:0`, { canvas: lostStandIn, level: LEVELS.length, cx: 0, cy: 0, stale: false, used: 1, awaits: null, byArt: false });

    expect(cache.auditBackingStores(false)).toBe(true);
    expect(chunks.has('4:0:0')).toBe(true);
    expect(chunks.has('4:1:0')).toBe(false);
    expect(chunks.has(`${LEVELS.length}:0:0`)).toBe(false);
    expect(blankView.width).toBe(0);
    expect(lostStandIn.width).toBe(0);

    // Second audit with all healthy canvases is a no-op.
    expect(cache.auditBackingStores(false)).toBe(false);
    cache.dispose();
  });

  it('rebuilds all cached chunks and auxiliary canvases on forceReset (contextrestored)', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const internal = cache as unknown as {
      chunks: Map<string, { canvas: FakeCanvas; level: number; cx: number; cy: number; stale: boolean; used: number; awaits: null; byArt: boolean }>;
      softPool: Map<string, FakeCanvas>;
    };
    const ch = new FakeCanvas(512, 512);
    internal.chunks.set('4:0:0', { canvas: ch, level: 4, cx: 0, cy: 0, stale: false, used: 1, awaits: null, byArt: false });
    const oldColor = internal.softPool.get('color');

    expect(cache.auditBackingStores(true)).toBe(true);
    expect(internal.chunks.size).toBe(0);
    expect(ch.width).toBe(0);
    expect(oldColor?.width).toBe(0);
    // Soft layers were rebuilt onto fresh canvases.
    const newColor = internal.softPool.get('color');
    expect(newColor).toBeDefined();
    expect(newColor).not.toBe(oldColor);
    expect(newColor!.width).toBeGreaterThan(0);

    cache.dispose();
    expect(internal.softPool.size).toBe(0);
    expect(newColor!.width).toBe(0);
  });

  it('immediately drops a visible chunk whose 2D context is lost during draw()', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const chunks = (cache as unknown as {
      chunks: Map<string, { canvas: FakeCanvas; level: number; cx: number; cy: number; stale: boolean; used: number; awaits: null; byArt: boolean }>;
    }).chunks;

    const targetLevel = TerrainCache.levelFor(1);
    const lost = new FakeCanvas(512, 512);
    lost.ctx.lost = true;
    chunks.set(`${targetLevel}:0:0`, { canvas: lost, level: targetLevel, cx: 0, cy: 0, stale: false, used: 1, awaits: null, byArt: false });

    const screen = new FakeCanvas(512, 512);
    // Zero budget prevents immediate repaint so we can verify the lost chunk was dropped and counted as missing.
    cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);

    expect(lost.width).toBe(0);
    expect(cache.lastStats.missing).toBeGreaterThan(0);
    cache.dispose();
  });

  it('evicts a visible chunk that silently cleared and restored between frames (isContextLost === false, alpha === 0)', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const chunks = (cache as unknown as {
      chunks: Map<string, { canvas: FakeCanvas; level: number; cx: number; cy: number; stale: boolean; used: number; awaits: null; byArt: boolean }>;
    }).chunks;

    const targetLevel = TerrainCache.levelFor(1);
    const restoredBlank = new FakeCanvas(512, 512);
    restoredBlank.ctx.lost = false;
    restoredBlank.ctx.alpha = 0;
    chunks.set(`${targetLevel}:0:0`, { canvas: restoredBlank, level: targetLevel, cx: 0, cy: 0, stale: false, used: 1, awaits: null, byArt: false });

    const screen = new FakeCanvas(512, 512);
    // The visible-chunk alpha probe is throttled to BLANK_CHECK_EVERY (24 on non-WebKit, 6 on WebKit).
    for (let i = 0; i < 24 && chunks.has(`${targetLevel}:0:0`); i++) {
      cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);
    }

    expect(restoredBlank.width).toBe(0);
    expect(chunks.has(`${targetLevel}:0:0`)).toBe(false);
    expect(cache.lastStats.missing).toBeGreaterThan(0);
    cache.dispose();
  });

  it('throttles visible-chunk getImageData probes over 48 consecutive healthy draws', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const chunks = (cache as unknown as {
      chunks: Map<string, { canvas: FakeCanvas; level: number; cx: number; cy: number; stale: boolean; used: number; awaits: null; byArt: boolean }>;
    }).chunks;

    const targetLevel = TerrainCache.levelFor(1);
    let readbacks = 0;
    const healthy = new FakeCanvas(512, 512);
    const origGetImageData = healthy.ctx.getImageData;
    healthy.ctx.getImageData = (x, y, w, h) => {
      readbacks++;
      return origGetImageData(x, y, w, h);
    };
    chunks.set(`${targetLevel}:0:0`, { canvas: healthy, level: targetLevel, cx: 0, cy: 0, stale: false, used: 1, awaits: null, byArt: false });

    const screen = new FakeCanvas(512, 512);
    for (let i = 0; i < 48; i++) {
      cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);
    }

    // At most 1 readback per BLANK_CHECK_EVERY draws (2 in 48 draws on non-WebKit, 8 on WebKit), never per frame.
    expect(readbacks).toBeGreaterThan(0);
    expect(readbacks).toBeLessThanOrEqual(8);
    expect(chunks.has(`${targetLevel}:0:0`)).toBe(true);
    cache.dispose();
  });

  it('preserves the previous soft fallback without throwing when soft-layer allocation returns null during forceReset', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const internal = cache as unknown as {
      soft: { color: { canvas: FakeCanvas } } | null;
      softPool: Map<string, FakeCanvas>;
    };
    const prevSoft = internal.soft;
    const prevColor = internal.softPool.get('color');
    expect(prevSoft).not.toBeNull();
    expect(prevColor).toBeDefined();

    // Simulate persistent allocation failure where new OffscreenCanvas.getContext('2d') returns null.
    class NullCtxCanvas extends FakeCanvas {
      override getContext() {
        return null as unknown as FakeCtx;
      }
    }
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = NullCtxCanvas;

    expect(() => cache.auditBackingStores(true)).not.toThrow();
    expect(internal.soft).toBe(prevSoft);
    expect(internal.softPool.get('color')).toBe(prevColor);
    expect(prevColor!.width).toBeGreaterThan(0);

    cache.dispose();
  });

  it('defers and retries a failed soft-layer rebuild when the old soft pool had transparent pixels and allocation recovers', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const internal = cache as unknown as {
      soft: { color: { canvas: FakeCanvas } } | null;
      softPool: Map<string, FakeCanvas>;
    };
    const oldColor = internal.softPool.get('color')!;
    // Simulate a restored soft context whose pixels were cleared to transparent.
    oldColor.ctx.lost = false;
    oldColor.ctx.alpha = 0;

    // Reject replacement allocations during the forced reset.
    class NullCtxCanvas extends FakeCanvas {
      override getContext() {
        return null as unknown as FakeCtx;
      }
    }
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = NullCtxCanvas;
    expect(() => cache.auditBackingStores(true)).not.toThrow();
    expect(internal.softPool.get('color')).toBe(oldColor);

    // Restore allocation and draw the same view: deferred retry should replace the transparent soft layer.
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = FakeCanvas;
    const screen = new FakeCanvas(512, 512);
    for (let i = 0; i < 8; i++) {
      cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);
    }

    const newColor = internal.softPool.get('color')!;
    expect(newColor).not.toBe(oldColor);
    expect(oldColor.width).toBe(0);
    expect(newColor.ctx.getImageData(0, 0, 1, 1).data[3]).toBe(255);
    cache.dispose();
  });

  it('stops retrying deferred soft-layer rebuilds after the bounded retry cap under persistent allocation failure', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    let softNullAllocations = 0;
    class CountingNullCanvas extends FakeCanvas {
      constructor(w: number, h: number) {
        super(w, h);
        // Soft-layer canvases are world-scaled (not 512x512 chunks).
        if (w !== 512 || h !== 512) softNullAllocations++;
      }
      override getContext() {
        return null as unknown as FakeCtx;
      }
    }
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = CountingNullCanvas;
    cache.auditBackingStores(true);

    const screen = new FakeCanvas(512, 512);
    for (let i = 0; i < 20; i++) {
      cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);
    }
    const afterCap = softNullAllocations;
    expect(afterCap).toBeGreaterThan(1);
    for (let i = 0; i < 20; i++) {
      cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);
    }
    // No further soft-layer retry allocations once the bounded cap is reached.
    expect(softNullAllocations).toBe(afterCap);
    cache.dispose();
  });

  it('cancels an in-flight chunk paint job when a deferred soft-layer retry succeeds', () => {
    const cache = new TerrainCache(minimalView(), MAP_STYLES.atlas, 1);
    const internal = cache as unknown as {
      job: { key: string; lv: number; cx: number; cy: number; ring: boolean; canvas: FakeCanvas; out: { awaits: null }; artEpoch: number; terrainEpoch: number; steps: Generator<void, void, void> } | null;
      spare: FakeCanvas | null;
      softRebuildPending: boolean;
      softRetryAt: number;
      softRetries: number;
    };

    // Simulate a failed soft-layer rebuild queued for retry on the next draw.
    internal.softRebuildPending = true;
    internal.softRetryAt = 0;
    internal.softRetries = 0;

    // Seed an in-flight generator job paused mid-paint before the soft-layer swap.
    let resumed = false;
    function* pausedPaint(): Generator<void, void, void> {
      yield;
      resumed = true;
    }
    const steps = pausedPaint();
    steps.next(); // paused at yield
    const jobCanvas = new FakeCanvas(512, 512);
    internal.job = { key: '4:0:0', lv: 4, cx: 0, cy: 0, ring: false, canvas: jobCanvas, out: { awaits: null }, artEpoch: 0, terrainEpoch: 0, steps };

    // Isolate the replacement job from the real chunk painter so the test targets cancellation directly.
    (cache as unknown as { paintChunk: () => Generator<void, void, void> }).paintChunk = function* replacementPaint() {
      yield;
    };

    const screen = new FakeCanvas(512, 512);
    cache.draw(screen.getContext() as unknown as CanvasRenderingContext2D, { x: 100, y: 100, zoom: 1 }, 512, 512, 0);

    // The paused job was canceled instead of resuming and landing with the stale soft layer.
    expect(resumed).toBe(false);
    expect(internal.job?.steps).not.toBe(steps);
    expect(internal.softRebuildPending).toBe(false);
    cache.dispose();
  });
});
