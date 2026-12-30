import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  bucketForTurn,
  getPerfSummary,
  markTitleReady,
  PerfCollector,
  perfNow,
  recordEndTurn,
  recordStartToTurn1Ms,
  recordWasmLoadMs,
  resetGamePerf,
  setRendererMode,
  wasmResourceTiming,
} from './perfTelemetry';
import { FrameStats } from './frameTelemetry';

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('perfTelemetry', () => {
  it('assigns turn buckets cleanly (early 1-50, mid 51-120, late 121+)', () => {
    expect(bucketForTurn(1)).toBe('early');
    expect(bucketForTurn(50)).toBe('early');
    expect(bucketForTurn(51)).toBe('mid');
    expect(bucketForTurn(120)).toBe('mid');
    expect(bucketForTurn(121)).toBe('late');
    expect(bucketForTurn(350)).toBe('late');
  });

  it('computes p50, p95, and exact max per metric and folds deferred autosave IO', () => {
    const c = new PerfCollector();
    // 20 turns in early bucket: wasm 1..20, io 10..29, commit 2..21, total 13..70
    for (let t = 1; t <= 20; t++) {
      c.recordEndTurn(t, { wasm: t, io: t + 9, commit: t + 1, total: t * 3 + 10 });
    }
    // Fold 15ms autosave serialization into turn 20 (io 29 -> 44, total 70 -> 85).
    c.addTurnIoMs(20, 15);
    // Mismatched turn is ignored.
    c.addTurnIoMs(19, 999);

    const s = c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 });
    expect(s.turns.early).toEqual({
      n: 20,
      wasm: { p50: 10, p95: 19, max: 20 },
      io: { p50: 19, p95: 28, max: 44 },
      commit: { p50: 11, p95: 20, max: 21 },
      total: { p50: 40, p95: 67, max: 85 },
    });
    expect(s.turns.mid).toBeUndefined();
    expect(s.turns.late).toBeUndefined();
  });

  it('stays strictly zero-PII and under 2048 bytes even after 300 simulated turns', () => {
    vi.stubGlobal('devicePixelRatio', 2.04);
    vi.stubGlobal('navigator', { hardwareConcurrency: 10, userAgent: 'Mozilla/5.0 SecretBrowser/99.0' });
    vi.stubGlobal('window', { innerWidth: 1440, innerHeight: 867, location: { href: 'https://playlegatum.com/?secret=1' } });

    const c = new PerfCollector();
    c.markTitleReady(742.6);
    c.recordWasmLoadMs(389.4);
    c.recordStartToTurn1Ms(215.2);
    c.setRendererMode('3d');

    for (let t = 1; t <= 300; t++) {
      const wasm = 20 + t * 2;
      const io = 5 + Math.floor(t / 4);
      const commit = 4 + Math.floor(t / 10);
      c.recordEndTurn(t, { wasm, io, commit, total: wasm + io + commit });
    }
    // Add an outlier earlier in late bucket so ring-buffer eviction still preserves exact max.
    c.recordEndTurn(301, { wasm: 1200, io: 150, commit: 90, total: 1440 });
    for (let t = 302; t <= 600; t++) {
      c.recordEndTurn(t, { wasm: 100, io: 15, commit: 10, total: 125 });
    }

    const fs = new FrameStats();
    for (let i = 0; i < 90; i++) fs.frame(16.6);
    for (let i = 0; i < 10; i++) fs.frame(42);
    fs.input(18);
    fs.input(31);

    const summary = c.summary(fs.health());
    const serialized = JSON.stringify(summary);

    // Compact size budget: strictly under 2 KB.
    expect(serialized.length).toBeLessThan(2048);

    // Exact max preserved despite >256 samples in late bucket.
    expect(summary.turns.early?.n).toBe(50);
    expect(summary.turns.mid?.n).toBe(70);
    expect(summary.turns.late?.n).toBe(480);
    expect(summary.turns.late?.total.max).toBe(1440);
    expect(summary.turns.late?.wasm.max).toBe(1200);

    // Coarse zero-PII env values.
    expect(summary.env).toEqual({ renderer: '3d', dpr: 2, cores: 16, viewport: { w: 1400, h: 900 }, form: 'desktop', os: 'other', browser: 'other', shell: 'web' });
    expect(summary.load).toEqual({ titleMs: 743, wasmMs: 389, startToTurn1Ms: 215 });
    expect(summary.frame).toEqual({ frames: 100, frameP95Ms: 42, droppedPct: 10, inputP95Ms: 31 });

    // Zero-PII invariant: no userAgent, URLs, or unexpected keys/strings anywhere in payload.
    expect(serialized).not.toContain('Mozilla');
    expect(serialized).not.toContain('SecretBrowser');
    expect(serialized).not.toContain('playlegatum');
    expect(serialized).not.toContain('secret');
    expect(Object.keys(summary).sort()).toEqual(['env', 'frame', 'load', 'turns', 'v']);
    expect(Object.keys(summary.env).sort()).toEqual(['browser', 'cores', 'dpr', 'form', 'os', 'renderer', 'shell', 'viewport']);
  });

  it('preserves session load funnel on game reset while clearing per-game turn samples', () => {
    const c = new PerfCollector();
    c.markTitleReady(500);
    c.recordWasmLoadMs(250);
    c.recordStartToTurn1Ms(180);
    c.setRendererMode('3d');
    c.recordEndTurn(1, { wasm: 30, io: 5, commit: 4, total: 39 });

    // Idempotent session marks do not overwrite first load timings.
    c.markTitleReady(9999);
    c.recordWasmLoadMs(8888);

    c.resetGame();
    const afterReset = c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 });
    expect(afterReset.load).toEqual({ titleMs: 500, wasmMs: 250 });
    expect(afterReset.turns).toEqual({});
    expect(afterReset.frame).toBeUndefined();
    expect(afterReset.env.renderer).toBe('3d');
  });

  it('handles missing browser performance and window APIs gracefully', () => {
    vi.stubGlobal('performance', undefined);
    vi.stubGlobal('window', undefined);
    vi.stubGlobal('navigator', undefined);
    vi.stubGlobal('devicePixelRatio', undefined);

    expect(perfNow()).toBeNull();
    const c = new PerfCollector();
    c.markTitleReady();
    const s = c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 });
    expect(s.load).toEqual({});
    expect(s.env).toEqual({ renderer: '2d', dpr: 1 });
  });

  it('times a game start to its first map draw and splits the engine load', () => {
    const c = new PerfCollector();
    c.recordWasmResource(wasmResourceTiming([
      { name: 'https://playlegatum.com/assets/legatum_bg-1a2b.wasm', startTime: 100, responseEnd: 1_340.4, encodedBodySize: 3_456_789, transferSize: 3_457_000 } as unknown as PerformanceEntry,
    ]));
    c.recordTerrainMs(612.2);
    c.markGameStart(10_000);
    c.resetGame();
    c.recordNewGameMs(1_480.6);
    c.recordStartToTurn1Ms(1_900);
    c.noteMapDrawn(18_250.4);
    c.noteMapDrawn(19_000); // later draws change nothing
    c.recordEndTurn(1, { wasm: 1, io: 1, commit: 1, total: 3 }, 175);
    c.recordEndTurn(2, { wasm: 1, io: 1, commit: 1, total: 3 }, 150);
    const s = c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 });
    expect(s.load).toEqual({ wasmDownloadMs: 1240, wasmKb: 3400, wasmCached: false, terrainMs: 612, startToTurn1Ms: 1900, newGameMs: 1481, firstDrawMs: 8250 });
    expect(s.env.heapMb).toBe(175);
    expect(s.prior).toBeUndefined();
    // A refused load during play (bad save file) ends with a message, not a map: the open game's timing stays, in
    // this and every later checkpoint, and the next draw is not taken for a start.
    c.markGameStart(30_000);
    c.noteMapDrawn(30_010); // the old map is still on screen while the save is checked: not the new game's draw
    c.markGameStartEnded();
    c.noteMapDrawn(40_000);
    c.recordEndTurn(3, { wasm: 1, io: 1, commit: 1, total: 3 }, 150);
    expect(c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 }).load.firstDrawMs).toBe(8250);
    // A start that replaced the game and then failed has no first draw of its own.
    c.markGameStart(50_000);
    c.resetGame();
    c.markGameStartEnded();
    expect(c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 }).load.firstDrawMs).toBeUndefined();
    // A load that replaces the game: draws of the old map before the swap are ignored, the new map's first draw counts.
    c.markGameStart(60_000);
    c.noteMapDrawn(60_005);
    c.resetGame();
    c.noteMapDrawn(61_000);
    expect(c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 }).load.firstDrawMs).toBe(1000);
    // Reloading the same game keeps its samples (no reset) but still counts the reloaded map's first draw.
    c.markGameStart(70_000);
    c.noteMapDrawn(70_005);
    c.markGameReplaced();
    c.noteMapDrawn(70_500);
    expect(c.summary({ frames: 0, frameP95Ms: 0, droppedPct: 0, inputP95Ms: 0 }).load.firstDrawMs).toBe(500);
    // A cached engine, and no resource entry.
    expect(wasmResourceTiming([{ name: '/x/legatum_bg.wasm', startTime: 5, responseEnd: 9, encodedBodySize: 2048, transferSize: 0 } as unknown as PerformanceEntry])).toEqual({ downloadMs: 4, kb: 0, cached: true });
    expect(wasmResourceTiming([{ name: '/x/app.js', startTime: 5, responseEnd: 9 } as unknown as PerformanceEntry])).toBeNull();
  });

  it('names the website build, when there is one', async () => {
    expect('build' in new PerfCollector().summary()).toBe(false);
    vi.resetModules();
    vi.stubEnv('VITE_LEGATUM_BUILD_ID', '1234567');
    const fresh = await import('./perfTelemetry');
    expect(new fresh.PerfCollector().summary().build).toBe('1234567');
    vi.unstubAllEnvs();
  });

  it('singleton helpers record and reset cleanly', () => {
    resetGamePerf();
    markTitleReady();
    recordWasmLoadMs(123);
    recordStartToTurn1Ms(77);
    setRendererMode('2d');
    recordEndTurn(5, { wasm: 10, io: 2, commit: 3, total: 15 });
    const s = getPerfSummary();
    expect(s.turns.early?.n).toBe(1);
    expect(s.load.startToTurn1Ms).toBe(77);
    resetGamePerf();
    expect(getPerfSummary().turns).toEqual({});
    expect(getPerfSummary().load.startToTurn1Ms).toBeUndefined();
  });
});
