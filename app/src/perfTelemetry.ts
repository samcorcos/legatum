// Compact, strictly zero-PII performance summary attached to game uploads (gameUpload.ts).
// Zero JSON serialization or sorting on hot paths: raw samples stay in bounded integer arrays
// and are summarized only when building an upload checkpoint.
import { getGameFrameHealth, resetGameFrameTelemetry, type FrameHealth } from './frameTelemetry';

export type TurnBucketName = 'early' | 'mid' | 'late';
export type RendererMode = '2d' | '3d';

export interface MetricStats {
  p50: number;
  p95: number;
  max: number;
}

export interface TurnBucketSummary {
  n: number;
  total: MetricStats;
  wasm: MetricStats;
  io: MetricStats;
  commit: MetricStats;
}

export interface PerfLoadFunnel {
  startedAtPhoneWidth?: boolean;
  titleMs?: number;
  wasmMs?: number;
  startToTurn1Ms?: number;
}

export interface PerfEnv {
  renderer: RendererMode;
  dpr: number;
  cores?: number;
  viewport?: { w: number; h: number };
}

export interface PerfSummary {
  v: 1;
  load: PerfLoadFunnel;
  turns: Partial<Record<TurnBucketName, TurnBucketSummary>>;
  frame?: FrameHealth;
  env: PerfEnv;
}

export interface TurnTimingSample {
  wasm: number;
  io: number;
  commit: number;
  total: number;
}

/** Max stored samples per turn bucket (early<=50 and mid<=70 are exact; late stays bounded O(1)). */
const MAX_BUCKET_SAMPLES = 256;

const clampMs = (ms: number): number => (Number.isFinite(ms) && ms > 0 ? Math.round(ms) : 0);

/** Safe high-resolution clock (ms from navigation start in browsers); null if unavailable. */
export function perfNow(): number | null {
  if (typeof performance === 'undefined' || typeof performance.now !== 'function') return null;
  const t = performance.now();
  return Number.isFinite(t) ? t : null;
}

/** Turn bucket: early (T1-50), mid (T51-120), late (T121+). */
export function bucketForTurn(turn: number): TurnBucketName {
  if (turn <= 50) return 'early';
  if (turn <= 120) return 'mid';
  return 'late';
}

function summarizeMetric(samples: number[], exactMax: number): MetricStats {
  if (!samples.length) return { p50: 0, p95: 0, max: exactMax };
  const sorted = samples.slice().sort((a, b) => a - b);
  const at = (p: number) => sorted[Math.min(sorted.length - 1, Math.max(0, Math.ceil(sorted.length * p) - 1))];
  return { p50: at(0.5), p95: at(0.95), max: Math.max(exactMax, sorted[sorted.length - 1]) };
}

class TurnBucket {
  n = 0;
  private cursor = 0;
  private lastIndex = -1;
  private total: number[] = [];
  private wasm: number[] = [];
  private io: number[] = [];
  private commit: number[] = [];
  private maxTotal = 0;
  private maxWasm = 0;
  private maxIo = 0;
  private maxCommit = 0;

  push(sample: TurnTimingSample) {
    const total = clampMs(sample.total);
    const wasm = clampMs(sample.wasm);
    const io = clampMs(sample.io);
    const commit = clampMs(sample.commit);
    this.n++;
    if (this.total.length < MAX_BUCKET_SAMPLES) {
      this.lastIndex = this.total.length;
      this.total.push(total);
      this.wasm.push(wasm);
      this.io.push(io);
      this.commit.push(commit);
    } else {
      this.lastIndex = this.cursor;
      this.total[this.cursor] = total;
      this.wasm[this.cursor] = wasm;
      this.io[this.cursor] = io;
      this.commit[this.cursor] = commit;
      this.cursor = (this.cursor + 1) % MAX_BUCKET_SAMPLES;
    }
    if (total > this.maxTotal) this.maxTotal = total;
    if (wasm > this.maxWasm) this.maxWasm = wasm;
    if (io > this.maxIo) this.maxIo = io;
    if (commit > this.maxCommit) this.maxCommit = commit;
  }

  /** Fold deferred autosave serialization into the most recently pushed turn in this bucket. */
  addLastIo(extraMs: number) {
    const add = clampMs(extraMs);
    if (add <= 0 || this.lastIndex < 0) return;
    this.io[this.lastIndex] += add;
    this.total[this.lastIndex] += add;
    if (this.io[this.lastIndex] > this.maxIo) this.maxIo = this.io[this.lastIndex];
    if (this.total[this.lastIndex] > this.maxTotal) this.maxTotal = this.total[this.lastIndex];
  }

  summary(): TurnBucketSummary | null {
    if (this.n === 0) return null;
    return {
      n: this.n,
      total: summarizeMetric(this.total, this.maxTotal),
      wasm: summarizeMetric(this.wasm, this.maxWasm),
      io: summarizeMetric(this.io, this.maxIo),
      commit: summarizeMetric(this.commit, this.maxCommit),
    };
  }
}

function coarseCores(): number | undefined {
  const hc = typeof navigator !== 'undefined' ? navigator.hardwareConcurrency : undefined;
  if (typeof hc !== 'number' || !Number.isFinite(hc) || hc <= 0) return undefined;
  if (hc <= 2) return 2;
  if (hc <= 4) return 4;
  if (hc <= 8) return 8;
  if (hc <= 16) return 16;
  return 32;
}

function coarseDpr(): number {
  const raw = typeof globalThis.devicePixelRatio === 'number' ? globalThis.devicePixelRatio : 1;
  if (!Number.isFinite(raw) || raw <= 0) return 1;
  return Math.round(Math.min(4, Math.max(0.5, raw)) * 10) / 10;
}

function coarseViewport(): { w: number; h: number } | undefined {
  if (typeof window === 'undefined') return undefined;
  const w = window.innerWidth;
  const h = window.innerHeight;
  if (!Number.isFinite(w) || !Number.isFinite(h) || w <= 0 || h <= 0) return undefined;
  return {
    w: Math.max(100, Math.round(w / 100) * 100),
    h: Math.max(100, Math.round(h / 100) * 100),
  };
}

export class PerfCollector {
  private startedAtPhoneWidth?: boolean;
  private titleMs: number | null = null;
  private wasmMs: number | null = null;
  private startToTurn1Ms: number | null = null;
  private renderer: RendererMode = '2d';
  private buckets: Record<TurnBucketName, TurnBucket> = {
    early: new TurnBucket(),
    mid: new TurnBucket(),
    late: new TurnBucket(),
  };
  private lastTurn: { turn: number; bucket: TurnBucketName } | null = null;

  markTitleReady(nowMs: number | null = perfNow()) {
    if (this.titleMs !== null || nowMs === null) return;
    this.titleMs = clampMs(nowMs);
  }

  recordWasmLoadMs(durationMs: number) {
    if (this.wasmMs !== null || !Number.isFinite(durationMs) || durationMs < 0) return;
    this.wasmMs = clampMs(durationMs);
  }

  recordStartToTurn1Ms(durationMs: number) {
    if (!Number.isFinite(durationMs) || durationMs < 0) return;
    this.startToTurn1Ms = clampMs(durationMs);
  }

  setRendererMode(mode: RendererMode) {
    this.renderer = mode;
  }

  recordEndTurn(turn: number, sample: TurnTimingSample) {
    const bucket = bucketForTurn(turn);
    this.buckets[bucket].push(sample);
    this.lastTurn = { turn, bucket };
  }

  /** Fold deferred autosave serialization time into the just-completed turn's io/total. */
  addTurnIoMs(turn: number, extraMs: number) {
    if (!this.lastTurn || this.lastTurn.turn !== turn) return;
    this.buckets[this.lastTurn.bucket].addLastIo(extraMs);
  }

  getStartedAtPhoneWidth() {
    return this.startedAtPhoneWidth;
  }

  /** Reset per-game samples while preserving session load funnel (titleMs, wasmMs) and renderer mode. */
  resetGame(startedAtPhoneWidth?: boolean) {
    this.startedAtPhoneWidth = startedAtPhoneWidth;
    this.startToTurn1Ms = null;
    this.buckets = {
      early: new TurnBucket(),
      mid: new TurnBucket(),
      late: new TurnBucket(),
    };
    this.lastTurn = null;
  }

  summary(frameHealth: FrameHealth = getGameFrameHealth()): PerfSummary {
    const load: PerfLoadFunnel = {};
    if (this.startedAtPhoneWidth !== undefined) load.startedAtPhoneWidth = this.startedAtPhoneWidth;
    if (this.titleMs !== null) load.titleMs = this.titleMs;
    if (this.wasmMs !== null) load.wasmMs = this.wasmMs;
    if (this.startToTurn1Ms !== null) load.startToTurn1Ms = this.startToTurn1Ms;

    const turns: Partial<Record<TurnBucketName, TurnBucketSummary>> = {};
    for (const key of ['early', 'mid', 'late'] as const) {
      const s = this.buckets[key].summary();
      if (s) turns[key] = s;
    }

    const env: PerfEnv = { renderer: this.renderer, dpr: coarseDpr() };
    const cores = coarseCores();
    if (cores !== undefined) env.cores = cores;
    const viewport = coarseViewport();
    if (viewport !== undefined) env.viewport = viewport;

    const out: PerfSummary = { v: 1, load, turns, env };
    if (frameHealth.frames > 0) out.frame = frameHealth;
    return out;
  }
}

const collector = new PerfCollector();

export const markTitleReady = () => collector.markTitleReady();
export const recordWasmLoadMs = (durationMs: number) => collector.recordWasmLoadMs(durationMs);
export const recordStartToTurn1Ms = (durationMs: number) => collector.recordStartToTurn1Ms(durationMs);
export const setRendererMode = (mode: RendererMode) => collector.setRendererMode(mode);
export const recordEndTurn = (turn: number, sample: TurnTimingSample) => collector.recordEndTurn(turn, sample);
export const addTurnIoMs = (turn: number, extraMs: number) => collector.addTurnIoMs(turn, extraMs);
export const getStartedAtPhoneWidth = () => collector.getStartedAtPhoneWidth();
export const resetGamePerf = (startedAtPhoneWidth?: boolean) => {
  collector.resetGame(startedAtPhoneWidth);
  resetGameFrameTelemetry();
};
export const getPerfSummary = (): PerfSummary => collector.summary();
