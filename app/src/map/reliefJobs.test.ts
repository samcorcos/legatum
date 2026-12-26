// Relief patches arrive from a worker after the asking draw has finished. Whoever draws terrain (the game map, the title
// backdrop) must hear about a late arrival, or a range stays unpainted until something else repaints.
import { afterEach, describe, expect, it, vi } from 'vitest';

class FakeWorker {
  static last: FakeWorker | null = null;
  static throwOnPost = false;
  posted: unknown[] = [];
  terminated = false;
  private listeners = new Map<string, ((ev: Event) => void)[]>();
  constructor() { FakeWorker.last = this; }
  addEventListener(type: string, cb: (ev: Event) => void) {
    const list = this.listeners.get(type) ?? [];
    list.push(cb);
    this.listeners.set(type, list);
  }
  postMessage(m: unknown) {
    if (FakeWorker.throwOnPost) throw new Error('clone failed');
    this.posted.push(m);
  }
  terminate() { this.terminated = true; }
  reply(data: unknown) {
    for (const cb of this.listeners.get('message') ?? []) cb({ data } as MessageEvent);
  }
  emit(type: 'error' | 'messageerror') {
    for (const cb of this.listeners.get(type) ?? []) cb(new Event(type));
  }
}

afterEach(() => { FakeWorker.last = null; FakeWorker.throwOnPost = false; vi.unstubAllGlobals(); vi.resetModules(); });

describe('relief jobs', () => {
  it('reports pending work, then tells listeners when a patch lands late', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    const jobs = await import('./reliefJobs');
    const heard = vi.fn();
    const off = jobs.onReliefLoad(heard);
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-a')).toBeNull();
    // Asking again while it is building does not queue a second job.
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-a')).toBeNull();
    expect(FakeWorker.last!.posted).toHaveLength(1);
    expect(jobs.reliefPending()).toBe(true);
    expect(jobs.takeRelief()).toEqual([]);
    const id = (FakeWorker.last!.posted[0] as { id: number }).id;
    FakeWorker.last!.reply({ id, patch: { sig: 'sig-a' } });
    expect(heard).toHaveBeenCalledTimes(1);
    expect(jobs.reliefPending()).toBe(false);
    expect(jobs.takeRelief().map((p) => p.sig)).toEqual(['sig-a']);
    off();
  });

  it('keeps completed patches available for sibling caches without destructive splicing', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    const jobs = await import('./reliefJobs');
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-shared')).toBeNull();
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [6], 'sig-b-only')).toBeNull();
    const [j1, j2] = FakeWorker.last!.posted as { id: number }[];
    expect(jobs.reliefPending(new Set(['sig-shared']))).toBe(true);
    expect(jobs.reliefPending(new Set(['sig-other']))).toBe(false);

    FakeWorker.last!.reply({ id: j1.id, patch: { sig: 'sig-shared' } });
    FakeWorker.last!.reply({ id: j2.id, patch: { sig: 'sig-b-only' } });

    // Cache A only wants sig-shared; taking it does not steal sig-b-only or sig-shared from Cache B.
    const cacheAHave = new Set<string>();
    const forA = jobs.takeRelief(new Set(['sig-shared']), cacheAHave);
    expect(forA.map((p) => p.sig)).toEqual(['sig-shared']);
    for (const p of forA) cacheAHave.add(p.sig);
    expect(jobs.takeRelief(new Set(['sig-shared']), cacheAHave)).toEqual([]);

    const cacheBHave = new Set<string>();
    const forB = jobs.takeRelief(new Set(['sig-shared', 'sig-b-only']), cacheBHave);
    expect(forB.map((p) => p.sig)).toEqual(['sig-shared', 'sig-b-only']);

    // A later request for a completed sig returns the cached patch immediately without posting again.
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-shared')?.sig).toBe('sig-shared');
    expect(FakeWorker.last!.posted).toHaveLength(2);
  });

  it.each(['error', 'messageerror'] as const)('clears pending/asked and falls back synchronously on worker %s', async (eventType) => {
    vi.stubGlobal('Worker', FakeWorker);
    const jobs = await import('./reliefJobs');
    const heard = vi.fn();
    const off = jobs.onReliefLoad(heard);
    const codes = new Uint8Array(16).fill(3);
    codes[5] = 9;
    expect(jobs.requestRelief(4, 4, codes, [5], 'sig-fail')).toBeNull();
    expect(jobs.reliefPending()).toBe(true);

    FakeWorker.last!.emit(eventType);
    expect(FakeWorker.last!.terminated).toBe(true);
    expect(jobs.reliefPending()).toBe(false);
    expect(jobs.reliefPending(new Set(['sig-fail']))).toBe(false);
    expect(heard).toHaveBeenCalledTimes(1);

    // Re-requesting the failed sig succeeds synchronously instead of staying wedged in `asked`.
    const rebuilt = jobs.requestRelief(4, 4, codes, [5], 'sig-fail');
    expect(rebuilt?.sig).toBe('sig-fail');
    off();
  });

  it('recovers synchronously if worker postMessage throws', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    FakeWorker.throwOnPost = true;
    const jobs = await import('./reliefJobs');
    const codes = new Uint8Array(16).fill(3);
    codes[5] = 9;
    const patch = jobs.requestRelief(4, 4, codes, [5], 'sig-throw');
    expect(patch?.sig).toBe('sig-throw');
    expect(jobs.reliefPending()).toBe(false);
    expect(FakeWorker.last!.terminated).toBe(true);
  });

  it('builds at the scale asked for, over the same ground', async () => {
    vi.stubGlobal('Worker', undefined);
    const jobs = await import('./reliefJobs');
    const codes = new Uint8Array(16).fill(3);
    codes[5] = 9;
    const full = jobs.requestRelief(4, 4, codes, [5], 'full')!;
    const coarse = jobs.requestRelief(4, 4, codes, [5], 'coarse', 0.5)!;
    expect(coarse.scale).toBe(0.5);
    expect(coarse.w * coarse.h).toBeLessThan((full.w * full.h) / 10);
    // The same ground, give or take the rounding to two-unit pixels.
    for (const [a, b] of [[coarse.x0, full.x0], [coarse.y0, full.y0], [coarse.w / 0.5, full.w / full.scale], [coarse.h / 0.5, full.h / full.scale]]) expect(Math.abs(a - b)).toBeLessThanOrEqual(4);
    expect(coarse.rock.some((v, i) => i % 4 === 3 && v > 200)).toBe(true);
  });

  it('asks the worker for the same scale', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    const jobs = await import('./reliefJobs');
    jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-c', 0.5);
    expect(FakeWorker.last!.posted[0]).toMatchObject({ scale: 0.5 });
  });

  it('builds at once where there is no worker', async () => {
    vi.stubGlobal('Worker', undefined);
    const jobs = await import('./reliefJobs');
    const codes = new Uint8Array(16).fill(3);
    codes[5] = 9;
    const patch = jobs.requestRelief(4, 4, codes, [5], 'sig-b');
    expect(patch?.sig).toBe('sig-b');
    expect(jobs.reliefPending()).toBe(false);
  });
});

describe('TerrainCache relief retention and recovery (#3254)', () => {
  const origOffscreen = globalThis.OffscreenCanvas;
  const origImageData = globalThis.ImageData;
  const origDOMMatrix = globalThis.DOMMatrix;

  class FakeCanvas {
    width: number;
    height: number;
    readonly ctx = {
      getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
      putImageData: () => {},
      createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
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
    constructor(w: number, h: number) { this.width = w; this.height = h; }
    getContext() { return this.ctx; }
  }

  class FakeImageData {
    constructor(public data: Uint8ClampedArray, public width: number, public height: number) {}
  }

  function makeView(width: number, height: number, mountains: number[]) {
    const mset = new Set(mountains);
    const tiles = Array.from({ length: width * height }, (_, i) => ({
      explored: true,
      visible: true,
      terrain: mset.has(i) ? ('Mountains' as const) : ('Grassland' as const),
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
      players: [{ id: 0, name: 'Test', alive: true, era: 1, score: 0 }],
      rivers: [],
    } as unknown as import('../types').PlayerView;
  }

  function stubCanvasEnv() {
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = FakeCanvas;
    (globalThis as unknown as { ImageData: unknown }).ImageData = FakeImageData;
    if (typeof globalThis.DOMMatrix === 'undefined') {
      (globalThis as unknown as { DOMMatrix: unknown }).DOMMatrix = class { scale() { return this; } };
    }
  }

  function restoreCanvasEnv() {
    (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = origOffscreen;
    (globalThis as unknown as { ImageData: unknown }).ImageData = origImageData;
    (globalThis as unknown as { DOMMatrix: unknown }).DOMMatrix = origDOMMatrix;
  }

  it('recovers a delayed sibling patch evicted after 65 newer replies without changing terrain or prematurely retiring old relief', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    stubCanvasEnv();
    try {
      const [{ TerrainCache }, { MAP_STYLES }, { buildReliefPatch }, jobs] = await Promise.all([
        import('./terrain'),
        import('./style'),
        import('./relief'),
        import('./reliefJobs'),
      ]);
      const cache = new TerrainCache(makeView(6, 6, [7]), MAP_STYLES.atlas, 1);
      const internal = cache as unknown as {
        relief: Map<string, { patch: import('./relief').ReliefPatch }>;
        reliefWant: Map<string, number[]>;
        landRelief(): boolean;
      };
      // Deliver initial relief for [7].
      const initialJob = FakeWorker.last!.posted[0] as import('./reliefJobs').ReliefJob;
      const initialPatch = buildReliefPatch({ w: initialJob.w, h: initialJob.h, terrainAt: jobs.decodeTerrain(initialJob.codes) }, initialJob.tiles, initialJob.sig, initialJob.scale);
      FakeWorker.last!.reply({ id: initialJob.id, patch: initialPatch });
      expect(internal.landRelief()).toBe(true);
      expect([...internal.relief.keys()]).toEqual([initialJob.sig]);

      // Expand the range so the cache wants a new patch while keeping the old one until replacement arrives.
      cache.update(makeView(6, 6, [7, 8]));
      const replacementJob = FakeWorker.last!.posted[1] as import('./reliefJobs').ReliefJob;
      const replacementPatch = buildReliefPatch({ w: replacementJob.w, h: replacementJob.h, terrainAt: jobs.decodeTerrain(replacementJob.codes) }, replacementJob.tiles, replacementJob.sig, replacementJob.scale);
      FakeWorker.last!.reply({ id: replacementJob.id, patch: replacementPatch });

      // Before this sibling draws, 65 unrelated replies arrive and evict replacementJob from the 64-entry cache.
      for (let i = 0; i < 65; i++) {
        const sig = `evictor-${i}`;
        jobs.requestRelief(4, 4, new Uint8Array(16), [5], sig);
        const posted = FakeWorker.last!.posted.at(-1) as import('./reliefJobs').ReliefJob;
        FakeWorker.last!.reply({ id: posted.id, patch: { ...replacementPatch, sig } });
      }

      // Now the delayed sibling draws (landRelief) WITHOUT changing terrain:
      // 1) Old relief must NOT be retired yet while the replacement is absent.
      // 2) The missing replacement must be re-requested automatically.
      const postedBefore = FakeWorker.last!.posted.length;
      expect(internal.landRelief()).toBe(false);
      expect(internal.relief.has(initialJob.sig)).toBe(true);
      expect(FakeWorker.last!.posted.length).toBe(postedBefore + 1);
      const retryJob = FakeWorker.last!.posted.at(-1) as import('./reliefJobs').ReliefJob;
      expect(retryJob.sig).toBe(replacementJob.sig);

      // Once the retry reply arrives, the replacement lands and ONLY then is the old patch retired.
      FakeWorker.last!.reply({ id: retryJob.id, patch: replacementPatch });
      expect(internal.landRelief()).toBe(true);
      expect([...internal.relief.keys()]).toEqual([replacementJob.sig]);
    } finally {
      restoreCanvasEnv();
    }
  });

  it('recovers all multiple outstanding relief jobs after worker failure without changing terrain', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    stubCanvasEnv();
    try {
      const [{ TerrainCache }, { MAP_STYLES }, { buildReliefPatch }, jobs] = await Promise.all([
        import('./terrain'),
        import('./style'),
        import('./relief'),
        import('./reliefJobs'),
      ]);
      // Start with one delivered highland at tile 0 so we also assert old relief is kept until all replacements arrive.
      const cache = new TerrainCache(makeView(6, 6, [0]), MAP_STYLES.atlas, 1);
      const internal = cache as unknown as {
        relief: Map<string, { patch: import('./relief').ReliefPatch }>;
        reliefWant: Map<string, number[]>;
        landRelief(): boolean;
      };
      const oldJob = FakeWorker.last!.posted[0] as import('./reliefJobs').ReliefJob;
      const oldPatch = buildReliefPatch({ w: oldJob.w, h: oldJob.h, terrainAt: jobs.decodeTerrain(oldJob.codes) }, oldJob.tiles, oldJob.sig, oldJob.scale);
      FakeWorker.last!.reply({ id: oldJob.id, patch: oldPatch });
      expect(internal.landRelief()).toBe(true);
      expect([...internal.relief.keys()]).toEqual([oldJob.sig]);

      // Replace with two disconnected mountain ranges -> two outstanding jobs in the worker.
      cache.update(makeView(6, 6, [7, 28]));
      expect(internal.reliefWant.size).toBe(2);
      expect(FakeWorker.last!.posted).toHaveLength(3);
      // Old patch remains present while replacements are pending.
      expect(internal.relief.has(oldJob.sig)).toBe(true);

      // Worker fails while both jobs are still outstanding.
      FakeWorker.last!.emit('error');
      expect(jobs.reliefPending()).toBe(false);

      // Without calling cache.update() (no terrain change), landRelief() must synchronously recover BOTH wanted
      // patches via fallback and retire the obsolete old patch only now that both replacements are present.
      expect(internal.landRelief()).toBe(true);
      expect([...internal.relief.keys()].sort()).toEqual([...internal.reliefWant.keys()].sort());
      expect(internal.relief.has(oldJob.sig)).toBe(false);
    } finally {
      restoreCanvasEnv();
    }
  });
});
