// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { postGame, type TimelineEntry } from './postgame';
import { reconstructTurn } from './mapReplay';
import {
  activeTickerAtElapsedMs,
  buildExportSchedule,
  canExportReplay,
  DEFAULT_FINAL_HOLD_MS,
  DEFAULT_TARGET_BODY_MS,
  exportReplayVideo,
  MAX_TURN_MS,
  standingsAtTurn,
  turnAtElapsedMs,
} from './replayExporter';
import type { GameHistory, PlayerView, Terrain } from './types';
import { Game } from './wasm-pkg/legatum.js';

let cachedReplayBase: PlayerView | null = null;
function replayBase(): PlayerView {
  if (!cachedReplayBase) {
    const setup = JSON.parse(Game.standard_setup('1', 'Switzerland', 'Rome', 'Switzerland', 'Rome'));
    const g = new Game(JSON.stringify(setup));
    try { cachedReplayBase = JSON.parse(g.view(0)) as PlayerView; } finally { g.free(); }
  }
  return structuredClone(cachedReplayBase);
}

function makeReplayView(history: GameHistory | undefined, over: Partial<PlayerView> = {}): PlayerView {
  const base = replayBase();
  const proto = base.players[0]!;
  const width = 4;
  const height = 3;
  const terrain: Terrain[] = new Array(width * height).fill('Grassland');
  terrain[0] = 'Ocean';
  terrain[11] = 'Mountains';
  return {
    ...base,
    me: 0,
    team: 0,
    turn: 4,
    width,
    height,
    winner: 0,
    finished: true,
    standings: [],
    players: [
      { ...proto, id: 0, team: 0, faction: 'Switzerland', alive: true, name: 'Switzerland' },
      { ...proto, id: 1, team: 1, faction: 'Rome', alive: false, name: 'Rome' },
      { ...proto, id: 2, team: 2, faction: 'Egypt', alive: true, name: 'Egypt' },
      { ...proto, id: 3, team: 3, faction: 'Mongols', alive: true, name: 'Mongols' },
      { ...proto, id: 4, team: 4, faction: 'India', alive: true, name: 'India' },
    ],
    tiles: terrain.map((t) => ({
      explored: true,
      visible: true,
      terrain: t,
      ruin: false,
      owner: null,
    })),
    replay_terrain: terrain,
    history,
    ...over,
  };
}

const sampleHistory: GameHistory = {
  first_turn: 1,
  empires: [
    { vp: [0, 1, 4, 8], cities: [1, 1, 2, 2], population: [1, 2, 4, 5], science: [2, 3, 4, 5], gold: [50, 60, 70, 80], army: [10, 15, 25, 30], techs: [0, 1, 1, 2] },
    { vp: [1, 2, 2, 0], cities: [1, 1, 1, 0], population: [1, 2, 2, 0], science: [2, 2, 2, 0], gold: [50, 50, 50, 0], army: [10, 10, 5, 0], techs: [0, 0, 0, 0] },
    { vp: [0, 0, 3, 5], cities: [1, 1, 1, 1], population: [1, 1, 2, 2], science: [2, 2, 3, 3], gold: [50, 50, 50, 50], army: [10, 10, 10, 10], techs: [0, 0, 1, 1] },
    { vp: [0, 3, 3, 4], cities: [1, 1, 1, 1], population: [1, 1, 2, 2], science: [2, 2, 2, 2], gold: [50, 50, 50, 50], army: [10, 10, 10, 10], techs: [0, 0, 0, 1] },
    { vp: [0, 0, 1, 2], cities: [1, 1, 1, 1], population: [1, 1, 1, 1], science: [2, 2, 2, 2], gold: [50, 50, 50, 50], army: [10, 10, 10, 10], techs: [0, 0, 0, 0] },
  ],
  owner_deltas: [
    [[1, 0], [2, 0], [9, 1], [10, 1], [4, 2], [5, 3], [6, 4]],
    [[3, 0]],
    [[9, 0], [10, 0]],
    [[8, 0]],
  ],
  city_events: [
    { kind: 'Founded', turn: 1, tile: 1, owner: 0, name: 'Bern', capital: true },
    { kind: 'Founded', turn: 1, tile: 9, owner: 1, name: 'Rome', capital: true },
    { kind: 'Transferred', turn: 3, tile: 9, owner: 0 },
  ],
  chronicle: [
    { kind: 'Captured', turn: 3, city: 'Rome', by: 0, from: 1 },
    { kind: 'Eliminated', turn: 4, player: 1 },
    { kind: 'Won', turn: 4, team: 0, reason: 'Held 10 VP' },
  ],
};

function stubCanvas2D() {
  const texts: string[] = [];
  const fakeCtx = {
    canvas: { width: 640, height: 360 },
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    globalAlpha: 1,
    font: '',
    textAlign: 'left',
    textBaseline: 'top',
    setTransform: vi.fn(),
    clearRect: vi.fn(),
    fillRect: vi.fn(),
    strokeRect: vi.fn(),
    drawImage: vi.fn(),
    beginPath: vi.fn(),
    closePath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    arc: vi.fn(),
    rect: vi.fn(),
    fill: vi.fn(),
    stroke: vi.fn(),
    save: vi.fn(),
    restore: vi.fn(),
    measureText: vi.fn((t: string) => ({ width: t.length * 10 })),
    fillText: vi.fn((t: string) => { texts.push(t); }),
  } as unknown as CanvasRenderingContext2D;

  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(fakeCtx);
  return { fakeCtx, texts };
}

class FakeMediaRecorder {
  static isTypeSupported = vi.fn((mime: string) => mime === 'video/webm;codecs=vp9');
  static instances: FakeMediaRecorder[] = [];
  state: 'inactive' | 'recording' = 'inactive';
  mimeType: string;
  ondataavailable: ((ev: BlobEvent) => void) | null = null;
  onerror: (() => void) | null = null;
  onstop: (() => void) | null = null;

  constructor(_stream: MediaStream, opts?: MediaRecorderOptions) {
    this.mimeType = opts?.mimeType ?? 'video/webm';
    FakeMediaRecorder.instances.push(this);
  }

  start() {
    this.state = 'recording';
  }

  stop() {
    if (this.state === 'inactive') return;
    this.state = 'inactive';
    const chunk = new Blob([new Uint8Array([1, 2, 3, 4])], { type: this.mimeType });
    this.ondataavailable?.({ data: chunk } as BlobEvent);
    this.onstop?.();
  }
}

afterEach(() => {
  FakeMediaRecorder.instances = [];
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('replayExporter', () => {
  it('validates replay export eligibility including ownership baseline and partial histories', () => {
    const view = makeReplayView(sampleHistory);
    const pg = postGame(view);
    expect(canExportReplay(view, pg)).toBe(true);

    // Partial history starting at turn 10 with valid turn-10 baseline is exportable.
    const partial = makeReplayView({ ...sampleHistory, first_turn: 10 }, { turn: 13 });
    expect(canExportReplay(partial, postGame(partial))).toBe(true);

    // Missing ownership baseline on first available turn blocks export.
    const emptyBaseline = makeReplayView({
      ...sampleHistory,
      owner_deltas: [[], [[3, 0]], [[9, 0]], [[8, 0]]],
    });
    expect(canExportReplay(emptyBaseline, postGame(emptyBaseline))).toBe(false);

    // Missing deltas blocks export.
    const noDeltas = makeReplayView({ ...sampleHistory, owner_deltas: [] });
    expect(canExportReplay(noDeltas, postGame(noDeltas))).toBe(false);
  });

  it('scales clip pacing to ~30s for full games and shorter clips for brief histories', () => {
    const longSched = buildExportSchedule(1, 150, []);
    expect(longSched.bodyDurationMs).toBeCloseTo(DEFAULT_TARGET_BODY_MS, 2);
    expect(longSched.finalHoldMs).toBe(DEFAULT_FINAL_HOLD_MS);
    expect(longSched.totalDurationMs).toBeCloseTo(DEFAULT_TARGET_BODY_MS + DEFAULT_FINAL_HOLD_MS, 2);

    const shortSched = buildExportSchedule(1, 5, []);
    expect(shortSched.turnDurationMs).toBe(MAX_TURN_MS);
    expect(shortSched.bodyDurationMs).toBe(5 * MAX_TURN_MS);
    expect(shortSched.totalDurationMs).toBe(5 * MAX_TURN_MS + DEFAULT_FINAL_HOLD_MS);

    expect(turnAtElapsedMs(shortSched, 0)).toEqual({ turn: 1, holding: false, progress: 0 });
    expect(turnAtElapsedMs(shortSched, 600)).toEqual({
      turn: 2,
      holding: false,
      progress: 600 / shortSched.totalDurationMs,
    });
    expect(turnAtElapsedMs(shortSched, shortSched.bodyDurationMs + 500)).toEqual({
      turn: 5,
      holding: true,
      progress: (shortSched.bodyDurationMs + 500) / shortSched.totalDurationMs,
    });
  });

  it('derives top-4 living empire standings strictly from the selected turn', () => {
    const view = makeReplayView(sampleHistory);
    const pg = postGame(view)!;

    // Turn 2: Japan (3 VP), Rome (2 VP), You (1 VP), Egypt (0 VP) — India (0 VP, id 4) cut off at top 4.
    const t2 = standingsAtTurn(view, pg, 2, reconstructTurn(view, 2), 4);
    expect(t2.map((r) => [r.id, r.vp])).toEqual([
      [3, 3],
      [1, 2],
      [0, 1],
      [2, 0],
    ]);

    // Turn 4: Rome fell on turn 4, so Rome is excluded from living standings.
    const t4 = standingsAtTurn(view, pg, 4, reconstructTurn(view, 4), 4);
    expect(t4.map((r) => r.id)).not.toContain(1);
    expect(t4.map((r) => [r.id, r.vp])).toEqual([
      [0, 8],
      [2, 5],
      [3, 4],
      [4, 2],
    ]);
  });

  it('keeps ticker strictly limited to past/current recorded events and gives major events readable hold time', () => {
    const timeline: TimelineEntry[] = [
      { turn: 2, kind: 'GreatWork', icon: 'wonder', text: 'You completed Colossus', who: [0], tone: 'mine', yours: true, major: true, size: 1 },
      { turn: 3, kind: 'Captured', icon: 'cap', text: 'You captured Rome', who: [0, 1], tone: 'mine', yours: true, major: false, size: 1 },
      { turn: 4, kind: 'Won', icon: 'win', text: 'You won.', who: [0], tone: 'mine', yours: true, major: true, size: 1 },
    ];
    const sched = buildExportSchedule(1, 4, timeline, {
      minTurnMs: 500,
      maxTurnMs: 500,
      targetBodyMs: 2000,
      finalHoldMs: 1500,
      tickerHoldMs: 2400,
    });

    // Before turn 2: no future event leaks.
    expect(activeTickerAtElapsedMs(sched, 0)).toBeNull();
    // At turn 2 (500ms): major wonder event appears.
    expect(activeTickerAtElapsedMs(sched, 500)?.text).toBe('You completed Colossus');
    // At turn 3 (1000ms): major event guard keeps the major wonder readable for >=1400ms.
    expect(activeTickerAtElapsedMs(sched, 1000)?.text).toBe('You completed Colossus');
    // At turn 4 (1500ms): newer major Won event supersedes cleanly and stays through final hold.
    expect(activeTickerAtElapsedMs(sched, 1500)?.text).toBe('You won.');
    expect(activeTickerAtElapsedMs(sched, 3000)?.text).toBe('You won.');
  });

  it('exports beginning, changed-border, and final-hold frames, supports cancel without download, and allows repeat export', () => {
    const { texts } = stubCanvas2D();
    const stopTrack = vi.fn();
    const captureStream = vi.fn(() => ({ getTracks: () => [{ stop: stopTrack }] }) as unknown as MediaStream);
    Object.defineProperty(HTMLCanvasElement.prototype, 'captureStream', {
      configurable: true,
      writable: true,
      value: captureStream,
    });
    vi.stubGlobal('MediaRecorder', FakeMediaRecorder);

    const view = makeReplayView(sampleHistory);
    const pg = postGame(view)!;

    // 1. Complete export run
    let clock = 0;
    const frames: Array<() => void> = [];
    const progressTurns: number[] = [];
    const onComplete = vi.fn();
    const onCancel = vi.fn();

    exportReplayVideo(
      view,
      pg,
      {
        onProgress: (p) => progressTurns.push(p.turn),
        onComplete,
        onCancel,
      },
      {
        width: 640,
        height: 360,
        minTurnMs: 200,
        maxTurnMs: 200,
        targetBodyMs: 800,
        finalHoldMs: 400,
        suppressDownload: true,
        now: () => clock,
        scheduleFrame: (cb) => frames.push(cb),
        cancelFrame: () => {},
      },
    );

    // Step through turn 1, turn 3 (capital capture), final hold (measured from first victory frame at 900ms), and completion.
    const steps = [200, 400, 600, 900, 1250, 1300];
    for (const t of steps) {
      clock = t;
      const next = frames.shift();
      next?.();
    }

    expect(progressTurns).toContain(1);
    expect(progressTurns).toContain(3);
    expect(progressTurns).toContain(4);
    expect(texts).toContain('Turn 1');
    expect(texts).toContain('Turn 3');
    expect(texts).toContain('Turn 4');
    expect(texts).toContain('L E G A T U M');
    expect(onComplete).toHaveBeenCalledOnce();
    expect(onComplete.mock.calls[0][0]).toBe('legatum-timelapse-t1-t4.webm');
    expect(onComplete.mock.calls[0][1]).toBeGreaterThan(0);
    expect(onCancel).not.toHaveBeenCalled();
    expect(stopTrack).toHaveBeenCalled();

    // 2. Cancelled export never calls onComplete and allows clean repeat export.
    clock = 0;
    frames.length = 0;
    const onComplete2 = vi.fn();
    const onCancel2 = vi.fn();
    const handle = exportReplayVideo(
      view,
      pg,
      { onComplete: onComplete2, onCancel: onCancel2 },
      {
        width: 640,
        height: 360,
        minTurnMs: 200,
        maxTurnMs: 200,
        targetBodyMs: 800,
        finalHoldMs: 400,
        suppressDownload: true,
        now: () => clock,
        scheduleFrame: (cb) => frames.push(cb),
        cancelFrame: () => {},
      },
    );
    clock = 250;
    frames.shift()?.();
    handle.cancel();
    expect(onCancel2).toHaveBeenCalledOnce();
    expect(onComplete2).not.toHaveBeenCalled();

    // 3. Stalled / backgrounded tab jumping past turns or skipping the final hold cancels with retry guidance
    // and never reports success or triggers a download.
    clock = 0;
    frames.length = 0;
    const onCompleteStall = vi.fn();
    const onCancelStall = vi.fn();
    const onErrorStall = vi.fn();
    exportReplayVideo(
      view,
      pg,
      { onComplete: onCompleteStall, onCancel: onCancelStall, onError: onErrorStall },
      {
        width: 640,
        height: 360,
        minTurnMs: 200,
        maxTurnMs: 200,
        targetBodyMs: 800,
        finalHoldMs: 400,
        suppressDownload: true,
        now: () => clock,
        scheduleFrame: (cb) => frames.push(cb),
        cancelFrame: () => {},
      },
    );
    // Single delayed callback after the deadline (reproducing a backgrounded tab jumping [1 -> 4]).
    clock = 1250;
    frames.shift()?.();
    expect(onCompleteStall).not.toHaveBeenCalled();
    expect(onCancelStall).not.toHaveBeenCalled();
    expect(onErrorStall).toHaveBeenCalledOnce();
    expect(onErrorStall.mock.calls[0][0]).toMatch(/keep this tab in front/i);

    // 4. Stepping through every turn cleanly but stalling across the entire final hold also aborts cleanly.
    clock = 0;
    frames.length = 0;
    const onCompleteHoldSkip = vi.fn();
    const onErrorHoldSkip = vi.fn();
    exportReplayVideo(
      view,
      pg,
      { onComplete: onCompleteHoldSkip, onError: onErrorHoldSkip },
      {
        width: 640,
        height: 360,
        minTurnMs: 200,
        maxTurnMs: 200,
        targetBodyMs: 800,
        finalHoldMs: 400,
        suppressDownload: true,
        now: () => clock,
        scheduleFrame: (cb) => frames.push(cb),
        cancelFrame: () => {},
      },
    );
    for (const t of [200, 400, 600, 1250]) {
      clock = t;
      frames.shift()?.();
    }
    expect(onCompleteHoldSkip).not.toHaveBeenCalled();
    expect(onErrorHoldSkip).toHaveBeenCalledOnce();
    expect(onErrorHoldSkip.mock.calls[0][0]).toMatch(/keep this tab in front/i);

    // 5. Delayed first victory frame (995ms) must hold for the full configured finalHoldMs (400ms -> 1395ms)
    // and never complete prematurely at the original 1200ms wall-clock deadline.
    clock = 0;
    frames.length = 0;
    const onCompleteDelayedHold = vi.fn();
    const onErrorDelayedHold = vi.fn();
    exportReplayVideo(
      view,
      pg,
      { onComplete: onCompleteDelayedHold, onError: onErrorDelayedHold },
      {
        width: 640,
        height: 360,
        minTurnMs: 200,
        maxTurnMs: 200,
        targetBodyMs: 800,
        finalHoldMs: 400,
        suppressDownload: true,
        now: () => clock,
        scheduleFrame: (cb) => frames.push(cb),
        cancelFrame: () => {},
      },
    );
    for (const t of [200, 400, 600, 995, 1200]) {
      clock = t;
      frames.shift()?.();
    }
    expect(onCompleteDelayedHold).not.toHaveBeenCalled();
    expect(onErrorDelayedHold).not.toHaveBeenCalled();

    // Completing once the full 400ms hold has elapsed from the 995ms first victory frame.
    clock = 1395;
    frames.shift()?.();
    expect(onCompleteDelayedHold).toHaveBeenCalledOnce();
    expect(onErrorDelayedHold).not.toHaveBeenCalled();
  });

  it('allows cancelling while recorder finalization is pending asynchronously, suppressing completion and download (#3256)', () => {
    stubCanvas2D();
    const stopTrack = vi.fn();
    const captureStream = vi.fn(() => ({ getTracks: () => [{ stop: stopTrack }] }) as unknown as MediaStream);
    Object.defineProperty(HTMLCanvasElement.prototype, 'captureStream', {
      configurable: true,
      writable: true,
      value: captureStream,
    });

    const finishAsyncStop: { fn: (() => void) | null } = { fn: null };
    class AsyncFinalizeMediaRecorder {
      static isTypeSupported = vi.fn(() => true);
      state: 'inactive' | 'recording' = 'inactive';
      mimeType = 'video/webm';
      ondataavailable: ((ev: BlobEvent) => void) | null = null;
      onerror: (() => void) | null = null;
      onstop: (() => void) | null = null;
      start() { this.state = 'recording'; }
      stop() {
        if (this.state === 'inactive') return;
        this.state = 'inactive';
        finishAsyncStop.fn = () => {
          this.ondataavailable?.({ data: new Blob([new Uint8Array([1, 2, 3])], { type: 'video/webm' }) } as BlobEvent);
          this.onstop?.();
        };
      }
    }
    vi.stubGlobal('MediaRecorder', AsyncFinalizeMediaRecorder);

    const view = makeReplayView(sampleHistory);
    const pg = postGame(view)!;

    let clock = 0;
    const frames: Array<() => void> = [];
    const onFinalizing = vi.fn();
    const onComplete = vi.fn();
    const onCancel = vi.fn();
    const onError = vi.fn();

    const handle = exportReplayVideo(
      view,
      pg,
      { onFinalizing, onComplete, onCancel, onError },
      {
        width: 640,
        height: 360,
        minTurnMs: 200,
        maxTurnMs: 200,
        targetBodyMs: 800,
        finalHoldMs: 400,
        suppressDownload: true,
        now: () => clock,
        scheduleFrame: (cb) => frames.push(cb),
        cancelFrame: () => {},
      },
    );

    // Advance through all turns + hold so exporter transitions into async finalizing.
    for (const t of [200, 400, 600, 800, 1200]) {
      clock = t;
      frames.shift()?.();
    }
    expect(onFinalizing).toHaveBeenCalledOnce();
    expect(onComplete).not.toHaveBeenCalled();

    // Cancel while MediaRecorder is still finalizing.
    handle.cancel();
    expect(onCancel).toHaveBeenCalledOnce();
    expect(stopTrack).toHaveBeenCalled();

    // When MediaRecorder's async onstop eventually fires, onComplete must NOT fire and onCancel must not fire twice.
    finishAsyncStop.fn?.();
    expect(onComplete).not.toHaveBeenCalled();
    expect(onError).not.toHaveBeenCalled();
    expect(onCancel).toHaveBeenCalledOnce();
  });
});
