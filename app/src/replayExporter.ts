/**
 * Offscreen 16:9 canvas video exporter for the Post-Game Map Replay (#1029).
 *
 * Reuses `drawReplayTerrain` / `drawReplayTurn` (with emphasized borders for video readability)
 * and `startTimelapseRecording` (`MediaRecorder` + MIME/extension selection) to produce a
 * deterministic-pacing `.webm` / `.mp4` clip with baked-in Turn/Era + top-4 standings and a
 * synchronized Chronicle ticker.
 */
import { ERA_NAMES } from './data';
import { drawReplayTerrain, drawReplayTurn, minimapLayout, type MinimapLayout } from './mapReplayDraw';
import { hasMapReplay, reconstructTurn, replayTerrain, type ReplayTurnState } from './mapReplay';
import { eraAt, seriesOf, type PostGame, type ReportEmpire, type TimelineEntry } from './postgame';
import { playerColor } from './theme';
import {
  isTimelapseRecordingSupported,
  startTimelapseRecording,
  type TimelapseRecorderHandle,
} from './timelapseRecorder';
import type { PlayerId, PlayerView } from './types';

export const EXPORT_WIDTH = 1920;
export const EXPORT_HEIGHT = 1080;
export const EXPORT_FPS = 30;
export const DEFAULT_TARGET_BODY_MS = 28_000;
export const DEFAULT_FINAL_HOLD_MS = 2_000;
export const MIN_TURN_MS = 120;
export const MAX_TURN_MS = 600;
export const TICKER_HOLD_MS = 2_400;
export const MAJOR_TICKER_GUARD_MS = 1_400;

const MAT_BG = '#1b1610';
const MAT_BORDER = '#8f723b';
const CARD_BG = 'rgba(245, 237, 217, 0.93)';
const CARD_BORDER = '#2b2419';
const CARD_RULE = 'rgba(43, 36, 25, 0.22)';
const INK_DARK = '#2b2419';
const INK_MUTED = '#5c4d36';
const ACCENT_GILT = '#8f6f1c';
const DISPLAY_FONT = 'Georgia, "Times New Roman", serif';
const SANS_FONT = 'system-ui, -apple-system, "Segoe UI", sans-serif';

export interface ExportScheduleOptions {
  targetBodyMs?: number;
  finalHoldMs?: number;
  minTurnMs?: number;
  maxTurnMs?: number;
  tickerHoldMs?: number;
}

export interface ScheduledTickerEvent {
  entry: TimelineEntry;
  startMs: number;
}

export interface ExportSchedule {
  firstTurn: number;
  lastTurn: number;
  turnCount: number;
  turnDurationMs: number;
  bodyDurationMs: number;
  finalHoldMs: number;
  totalDurationMs: number;
  tickerHoldMs: number;
  tickerEvents: ScheduledTickerEvent[];
}

export interface ExportTurnSample {
  turn: number;
  holding: boolean;
  /** Overall export progress in `[0, 1]`. */
  progress: number;
}

export interface ExportStanding {
  id: PlayerId;
  label: string;
  color: string;
  vp: number;
  cities: number;
  tiles: number;
  winner: boolean;
}

export interface ExportProgress {
  progress: number;
  turn: number;
  lastTurn: number;
  holding: boolean;
}

export interface ExportReplayCallbacks {
  onProgress?: (progress: ExportProgress) => void;
  onFinalizing?: () => void;
  onComplete?: (filename: string, bytes: number) => void;
  onCancel?: () => void;
  onError?: (message: string) => void;
}

export interface ExportReplayOptions extends ExportScheduleOptions {
  width?: number;
  height?: number;
  fps?: number;
  focus?: PlayerId | null;
  reduceMotion?: boolean;
  suppressDownload?: boolean;
  /** Injectable clock/scheduler hooks for deterministic tests. */
  now?: () => number;
  scheduleFrame?: (cb: () => void) => number;
  cancelFrame?: (id: number) => void;
}

export interface ReplayExportHandle {
  cancel(): void;
}

/**
 * Offer replay video export only when the finished view carries valid map replay deltas,
 * turn history, and a non-empty ownership baseline on the first available turn.
 */
export function canExportReplay(view: PlayerView, pg: PostGame | null): boolean {
  if (!pg || !hasMapReplay(view)) return false;
  if (pg.lastTurn < pg.firstTurn) return false;
  const h = view.history;
  if (!h || !h.empires.length || !h.empires[0]?.vp.length) return false;
  const baseline = reconstructTurn(view, pg.firstTurn);
  return baseline.tileCounts.size > 0;
}

function isNotableTickerEvent(ev: TimelineEntry): boolean {
  return ev.major || ev.kind === 'Captured' || ev.kind === 'War';
}

/**
 * Build a deterministic timeline mapping output milliseconds to recorded turns and
 * notable Chronicle ticker events.
 */
export function buildExportSchedule(
  firstTurn: number,
  lastTurn: number,
  timeline: readonly TimelineEntry[],
  opts: ExportScheduleOptions = {},
): ExportSchedule {
  const safeLast = Math.max(firstTurn, lastTurn);
  const turnCount = safeLast - firstTurn + 1;
  const targetBodyMs = opts.targetBodyMs ?? DEFAULT_TARGET_BODY_MS;
  const finalHoldMs = Math.max(0, opts.finalHoldMs ?? DEFAULT_FINAL_HOLD_MS);
  const minTurnMs = opts.minTurnMs ?? MIN_TURN_MS;
  const maxTurnMs = opts.maxTurnMs ?? MAX_TURN_MS;
  const tickerHoldMs = opts.tickerHoldMs ?? TICKER_HOLD_MS;

  const rawTurnMs = targetBodyMs / turnCount;
  const turnDurationMs = Math.max(minTurnMs, Math.min(maxTurnMs, rawTurnMs));
  const bodyDurationMs = turnCount * turnDurationMs;
  const totalDurationMs = bodyDurationMs + finalHoldMs;

  const inRange = timeline.filter((ev) => ev.turn >= firstTurn && ev.turn <= safeLast);
  const notable = inRange.filter(isNotableTickerEvent);
  const source = notable.length > 0 ? notable : inRange;

  // Keep at most one event per turn (preferring major events, then latest recorded on that turn).
  const byTurn = new Map<number, TimelineEntry>();
  for (const ev of source) {
    const prev = byTurn.get(ev.turn);
    if (!prev || (ev.major && !prev.major) || (ev.major === prev.major)) {
      byTurn.set(ev.turn, ev);
    }
  }

  const tickerEvents: ScheduledTickerEvent[] = [...byTurn.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([turn, entry]) => ({
      entry,
      startMs: (turn - firstTurn) * turnDurationMs,
    }));

  return {
    firstTurn,
    lastTurn: safeLast,
    turnCount,
    turnDurationMs,
    bodyDurationMs,
    finalHoldMs,
    totalDurationMs,
    tickerHoldMs,
    tickerEvents,
  };
}

/** Deterministic mapping from elapsed export time (ms) to the recorded turn index. */
export function turnAtElapsedMs(schedule: ExportSchedule, elapsedMs: number): ExportTurnSample {
  const clamped = Math.max(0, elapsedMs);
  const progress = schedule.totalDurationMs > 0
    ? Math.min(1, clamped / schedule.totalDurationMs)
    : 1;

  if (clamped >= schedule.bodyDurationMs) {
    return {
      turn: schedule.lastTurn,
      holding: schedule.finalHoldMs > 0,
      progress,
    };
  }

  const idx = Math.min(
    schedule.turnCount - 1,
    Math.floor(clamped / schedule.turnDurationMs),
  );
  return {
    turn: schedule.firstTurn + idx,
    holding: false,
    progress,
  };
}

/**
 * Pick the active recorded Chronicle ticker entry at `elapsedMs`.
 * Strictly limited to events at or before the current turn, giving major events enough
 * display time to read without leaking future turns.
 */
export function activeTickerAtElapsedMs(
  schedule: ExportSchedule,
  elapsedMs: number,
): TimelineEntry | null {
  const sample = turnAtElapsedMs(schedule, elapsedMs);
  const clamped = Math.max(0, elapsedMs);

  let chosen: ScheduledTickerEvent | null = null;
  for (const item of schedule.tickerEvents) {
    if (item.entry.turn > sample.turn || item.startMs > clamped) break;
    if (!chosen) {
      chosen = item;
      continue;
    }
    // Keep a recent major event readable unless superseded by another major event
    // or the minimum guard window has passed.
    if (
      chosen.entry.major
      && !item.entry.major
      && clamped - chosen.startMs < MAJOR_TICKER_GUARD_MS
    ) {
      continue;
    }
    chosen = item;
  }

  if (!chosen) return null;

  // During the final hold, keep the ending landmark visible for the whole hold.
  if (sample.holding && (chosen.entry.turn === schedule.lastTurn || chosen.entry.major)) {
    return chosen.entry;
  }

  if (clamped - chosen.startMs <= schedule.tickerHoldMs) {
    return chosen.entry;
  }
  return null;
}

/**
 * Derive top-N living empire standings strictly from the recorded history at `turn`.
 */
export function standingsAtTurn(
  view: PlayerView,
  pg: PostGame,
  turn: number,
  turnState: ReplayTurnState,
  limit = 4,
): ExportStanding[] {
  const h = view.history;
  if (!h) return [];
  const idx = Math.max(0, turn - h.first_turn);

  const rows: ExportStanding[] = [];
  for (const emp of pg.empires) {
    if (emp.fell !== undefined && turn >= emp.fell) continue;
    const vpSeries = seriesOf(h, 'vp', emp.id);
    const vp = vpSeries.length > 0 ? (vpSeries[Math.min(idx, vpSeries.length - 1)] ?? 0) : 0;
    const cities = turnState.cityCounts.get(emp.id) ?? 0;
    const tiles = turnState.tileCounts.get(emp.id) ?? 0;
    rows.push({
      id: emp.id,
      label: emp.label,
      color: playerColor(emp.id),
      vp,
      cities,
      tiles,
      winner: emp.winner,
    });
  }

  rows.sort((a, b) =>
    b.vp - a.vp
    || b.cities - a.cities
    || b.tiles - a.tiles
    || a.id - b.id,
  );
  return rows.slice(0, Math.max(1, limit));
}

function fitText(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string {
  if (ctx.measureText(text).width <= maxWidth) return text;
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = Math.ceil((lo + hi) / 2);
    if (ctx.measureText(`${text.slice(0, mid)}…`).width <= maxWidth) lo = mid;
    else hi = mid - 1;
  }
  return lo > 0 ? `${text.slice(0, lo)}…` : '…';
}

function formatEraBadge(eraNum: number): string {
  const name = ERA_NAMES[eraNum - 1] ?? `Era ${eraNum}`;
  return /\b(Age|Era)$/i.test(name) ? name : `${name} Era`;
}

function winnerHeadline(pg: PostGame): string {
  const winners = pg.empires.filter((e: ReportEmpire) => e.winner);
  if (winners.length === 0) return 'Match Concluded';
  if (winners.length === 1) return `Victory · ${winners[0].label}`;
  return `Victory · ${winners.map((w) => w.label).join(' & ')}`;
}

export interface ExportFrameParams {
  width: number;
  height: number;
  mapX: number;
  mapY: number;
  layout: MinimapLayout;
  focus: PlayerId | null;
  reduceMotion: boolean;
  holding: boolean;
  ticker: TimelineEntry | null;
}

/**
 * Composite a single 16:9 export frame onto `ctx`:
 * centered border-emphasized replay map + top-left Turn/Era & standings card +
 * synchronized bottom Chronicle ticker + subtle top-right LEGATUM wordmark.
 */
export function drawExportFrame(
  ctx: CanvasRenderingContext2D,
  base: CanvasImageSource,
  view: PlayerView,
  pg: PostGame,
  turnState: ReplayTurnState,
  params: ExportFrameParams,
) {
  const { width, height, mapX, mapY, layout, focus, reduceMotion, holding, ticker } = params;
  const s = height / EXPORT_HEIGHT;

  // 1. Dark parchment-ink mat background + subtle gilt map frame
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.fillStyle = MAT_BG;
  ctx.fillRect(0, 0, width, height);

  ctx.strokeStyle = MAT_BORDER;
  ctx.lineWidth = Math.max(1.5, 2.5 * s);
  ctx.strokeRect(
    Math.round(mapX) - 1,
    Math.round(mapY) - 1,
    Math.round(layout.w) + 2,
    Math.round(layout.h) + 2,
  );

  // 2. Border-emphasized map replay canvas
  drawReplayTurn(
    ctx,
    base,
    view.width,
    view.height,
    turnState,
    layout,
    1,
    focus,
    reduceMotion,
    { emphasizeBorders: true, offsetX: mapX, offsetY: mapY, skipClear: true },
  );

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;

  // 3. Top-left Turn/Era & top-4 living empire standings card (sized to stay legible when scaled down)
  const standings = standingsAtTurn(view, pg, turnState.turn, turnState, 4);
  const pad = Math.round(28 * s);
  const cardPadX = Math.round(26 * s);
  const cardPadY = Math.round(22 * s);
  const cardW = Math.round(460 * s);
  const headerH = Math.round(86 * s);
  const rowH = Math.round(44 * s);
  const victoryH = holding ? Math.round(46 * s) : 0;
  const cardH = cardPadY * 2 + headerH + standings.length * rowH + victoryH;

  ctx.fillStyle = CARD_BG;
  ctx.fillRect(pad, pad, cardW, cardH);
  ctx.strokeStyle = CARD_BORDER;
  ctx.lineWidth = Math.max(2, 3 * s);
  ctx.strokeRect(pad, pad, cardW, cardH);

  // Turn + Era header
  const eraText = formatEraBadge(eraAt(pg.eras, turnState.turn)).toUpperCase();
  ctx.fillStyle = INK_DARK;
  ctx.textAlign = 'left';
  ctx.textBaseline = 'top';
  ctx.font = `700 ${Math.round(46 * s)}px ${DISPLAY_FONT}`;
  ctx.fillText(`Turn ${turnState.turn}`, pad + cardPadX, pad + cardPadY);

  ctx.fillStyle = INK_MUTED;
  ctx.textAlign = 'right';
  ctx.font = `600 ${Math.round(26 * s)}px ${SANS_FONT}`;
  ctx.fillText(`/ ${pg.lastTurn}`, pad + cardW - cardPadX, pad + cardPadY + Math.round(14 * s));

  ctx.fillStyle = ACCENT_GILT;
  ctx.textAlign = 'left';
  ctx.font = `700 ${Math.round(22 * s)}px ${SANS_FONT}`;
  ctx.fillText(eraText, pad + cardPadX, pad + cardPadY + Math.round(52 * s));

  // Divider rule
  const ruleY = pad + cardPadY + headerH - Math.round(6 * s);
  ctx.strokeStyle = CARD_RULE;
  ctx.lineWidth = Math.max(1.5, 2 * s);
  ctx.beginPath();
  ctx.moveTo(pad + cardPadX, ruleY);
  ctx.lineTo(pad + cardW - cardPadX, ruleY);
  ctx.stroke();

  // Top-4 standings rows
  const dotR = Math.max(5, 9 * s);
  const vpReserve = Math.round(118 * s);
  const nameMaxW = cardW - cardPadX * 2 - dotR * 2 - Math.round(22 * s) - vpReserve;

  standings.forEach((row, i) => {
    const ry = pad + cardPadY + headerH + i * rowH + Math.round(6 * s);
    const cy = ry + Math.round(16 * s);

    ctx.beginPath();
    ctx.arc(pad + cardPadX + dotR, cy, dotR, 0, Math.PI * 2);
    ctx.fillStyle = row.color;
    ctx.fill();
    ctx.strokeStyle = INK_DARK;
    ctx.lineWidth = Math.max(1.5, 2 * s);
    ctx.stroke();

    ctx.fillStyle = INK_DARK;
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = `700 ${Math.round(28 * s)}px ${SANS_FONT}`;
    const label = fitText(ctx, row.label, nameMaxW);
    ctx.fillText(label, pad + cardPadX + dotR * 2 + Math.round(14 * s), cy);

    ctx.textAlign = 'right';
    ctx.font = `700 ${Math.round(28 * s)}px ${SANS_FONT}`;
    ctx.fillText(`${row.vp} VP`, pad + cardW - cardPadX, cy);
  });

  if (holding) {
    const vy = pad + cardPadY + headerH + standings.length * rowH + Math.round(24 * s);
    ctx.fillStyle = ACCENT_GILT;
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = `700 ${Math.round(24 * s)}px ${DISPLAY_FONT}`;
    ctx.fillText(fitText(ctx, winnerHeadline(pg), cardW - cardPadX * 2), pad + cardPadX, vy);
  }

  // 4. Subtle top-right LEGATUM wordmark inside a high-contrast ink pill (never straddles the map frame)
  ctx.save();
  ctx.font = `700 ${Math.round(24 * s)}px ${DISPLAY_FONT}`;
  const markText = 'L E G A T U M';
  const markPadX = Math.round(18 * s);
  const markW = Math.round(ctx.measureText(markText).width + markPadX * 2);
  const markH = Math.round(44 * s);
  const markX = width - pad - markW;
  const markY = pad;
  ctx.fillStyle = 'rgba(27, 22, 16, 0.84)';
  ctx.fillRect(markX, markY, markW, markH);
  ctx.strokeStyle = MAT_BORDER;
  ctx.lineWidth = Math.max(1.5, 2 * s);
  ctx.strokeRect(markX, markY, markW, markH);
  ctx.fillStyle = '#f5edd9';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(markText, markX + markW / 2, markY + markH / 2 + Math.round(1 * s));
  ctx.restore();

  // 5. Synchronized bottom Chronicle ticker banner (recorded events only)
  if (ticker) {
    const bannerH = Math.round(86 * s);
    const bannerW = Math.min(width - pad * 2, Math.round(1520 * s));
    const bannerX = Math.round((width - bannerW) / 2);
    const bannerY = height - pad - bannerH;

    ctx.fillStyle = CARD_BG;
    ctx.fillRect(bannerX, bannerY, bannerW, bannerH);
    ctx.strokeStyle = ticker.major ? ACCENT_GILT : CARD_BORDER;
    ctx.lineWidth = Math.max(2, (ticker.major ? 3.5 : 2.5) * s);
    ctx.strokeRect(bannerX, bannerY, bannerW, bannerH);

    // Turn pill
    const pillPadX = Math.round(20 * s);
    const turnTag = `T${ticker.turn}`;
    ctx.font = `700 ${Math.round(28 * s)}px ${SANS_FONT}`;
    const pillW = Math.max(Math.round(98 * s), Math.round(ctx.measureText(turnTag).width + 32 * s));
    ctx.fillStyle = ticker.major ? ACCENT_GILT : INK_DARK;
    ctx.fillRect(bannerX + pillPadX, bannerY + Math.round(14 * s), pillW, bannerH - Math.round(28 * s));

    ctx.fillStyle = '#fffaf0';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(turnTag, bannerX + pillPadX + pillW / 2, bannerY + bannerH / 2 + Math.round(1 * s));

    // Headline text
    const textX = bannerX + pillPadX + pillW + Math.round(22 * s);
    const textMaxW = bannerW - (textX - bannerX) - pillPadX;
    ctx.fillStyle = INK_DARK;
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = `700 ${Math.round(32 * s)}px ${SANS_FONT}`;
    ctx.fillText(fitText(ctx, ticker.text, textMaxW), textX, bannerY + bannerH / 2 + Math.round(1 * s));
  }
}

/**
 * Compute centered 16:9 map layout inside the export canvas.
 */
export function exportMapFrame(
  view: PlayerView,
  width = EXPORT_WIDTH,
  height = EXPORT_HEIGHT,
): { layout: MinimapLayout; mapX: number; mapY: number } {
  const padX = Math.round(width * 0.025);
  const padY = Math.round(height * 0.035);
  const layout = minimapLayout(view, width - padX * 2, height - padY * 2);
  const mapX = Math.round((width - layout.w) / 2);
  const mapY = Math.round((height - layout.h) / 2);
  return { layout, mapX, mapY };
}

/**
 * Export the finished game's replay as a recorded video on a dedicated offscreen 16:9 canvas.
 * Reuses `startTimelapseRecording` for MediaRecorder + MIME/extension handling.
 */
export function exportReplayVideo(
  view: PlayerView,
  pg: PostGame,
  callbacks: ExportReplayCallbacks = {},
  opts: ExportReplayOptions = {},
): ReplayExportHandle {
  if (!isTimelapseRecordingSupported()) {
    throw new Error('This browser cannot record video.');
  }
  if (!canExportReplay(view, pg)) {
    throw new Error('This replay does not have a complete map history to export.');
  }

  const width = opts.width ?? EXPORT_WIDTH;
  const height = opts.height ?? EXPORT_HEIGHT;
  const fps = opts.fps ?? EXPORT_FPS;
  const focus = opts.focus ?? null;
  const reduceMotion = Boolean(opts.reduceMotion);
  const schedule = buildExportSchedule(pg.firstTurn, pg.lastTurn, pg.timeline, opts);
  const { layout, mapX, mapY } = exportMapFrame(view, width, height);

  // Offscreen static terrain base (built once)
  const baseCanvas = document.createElement('canvas');
  baseCanvas.width = Math.max(1, Math.round(layout.w));
  baseCanvas.height = Math.max(1, Math.round(layout.h));
  const baseCtx = baseCanvas.getContext('2d');
  if (!baseCtx) throw new Error('Could not start the video export.');
  drawReplayTerrain(baseCtx, view.width, replayTerrain(view), layout, 1);

  // Offscreen 16:9 export canvas
  const exportCanvas = document.createElement('canvas');
  exportCanvas.width = width;
  exportCanvas.height = height;
  const exportCtx = exportCanvas.getContext('2d');
  if (!exportCtx) throw new Error('Could not start the video export.');

  const stateCache = new Map<number, ReplayTurnState>();
  const stateFor = (turn: number) => {
    let cached = stateCache.get(turn);
    if (!cached) {
      cached = reconstructTurn(view, turn);
      stateCache.set(turn, cached);
    }
    return cached;
  };

  let lastDrawnKey = '';
  const renderAt = (elapsedMs: number): ExportTurnSample => {
    const sample = turnAtElapsedMs(schedule, elapsedMs);
    const ticker = activeTickerAtElapsedMs(schedule, elapsedMs);
    // Keep periodic canvas writes during the final hold so MediaRecorder encodes the full hold duration.
    const holdPulse = sample.holding ? Math.floor(elapsedMs / 250) : 0;
    const drawKey = `${sample.turn}|${sample.holding ? 1 : 0}|${holdPulse}|${ticker ? `${ticker.turn}:${ticker.text}` : ''}`;
    if (drawKey !== lastDrawnKey) {
      lastDrawnKey = drawKey;
      drawExportFrame(exportCtx, baseCanvas, view, pg, stateFor(sample.turn), {
        width,
        height,
        mapX,
        mapY,
        layout,
        focus,
        reduceMotion,
        holding: sample.holding,
        ticker,
      });
    }
    return sample;
  };

  // Paint frame 0 before starting MediaRecorder so the stream starts with a full frame.
  const firstSample = renderAt(0);

  const now = opts.now ?? (() => performance.now());
  const scheduleFrame = opts.scheduleFrame ?? (
    typeof requestAnimationFrame === 'function'
      ? (cb: () => void) => requestAnimationFrame(cb)
      : (cb: () => void) => Number(setTimeout(cb, Math.round(1000 / fps)))
  );
  const cancelFrame = opts.cancelFrame ?? (
    typeof cancelAnimationFrame === 'function'
      ? (id: number) => cancelAnimationFrame(id)
      : (id: number) => clearTimeout(id)
  );

  type ExportPhase = 'recording' | 'finalizing' | 'cancelling' | 'done' | 'cancelled' | 'error';

  let rafId: number | null = null;
  let phase: ExportPhase = 'recording';
  let lastDrawnTurn = schedule.firstTurn;
  let holdStartedAt: number | null = null;
  let recorder: TimelapseRecorderHandle;

  const FOREGROUND_RETRY_MESSAGE = 'Keep this tab in front and try again.';

  const onVisibilityChange = () => {
    if (phase === 'recording' && typeof document !== 'undefined' && (document.hidden || document.visibilityState === 'hidden')) {
      abortWithError(FOREGROUND_RETRY_MESSAGE);
    }
  };

  const stopLoop = () => {
    if (rafId !== null) {
      cancelFrame(rafId);
      rafId = null;
    }
    if (typeof document !== 'undefined') {
      document.removeEventListener('visibilitychange', onVisibilityChange);
    }
  };

  const abortWithError = (message: string) => {
    if (phase !== 'recording' && phase !== 'finalizing') return;
    phase = 'error';
    stopLoop();
    recorder.cancel();
    callbacks.onError?.(message);
  };

  recorder = startTimelapseRecording(
    exportCanvas,
    schedule.firstTurn,
    {
      suppressDownload: opts.suppressDownload,
      onStop: (filename, bytes) => {
        if (phase !== 'recording' && phase !== 'finalizing') return;
        phase = 'done';
        stopLoop();
        callbacks.onComplete?.(filename, bytes);
      },
      onCancel: () => {
        stopLoop();
        if (phase === 'cancelling' || phase === 'recording' || phase === 'finalizing') {
          phase = 'cancelled';
          callbacks.onCancel?.();
        }
      },
      onError: (message) => {
        if (phase !== 'recording' && phase !== 'finalizing') return;
        phase = 'error';
        stopLoop();
        callbacks.onError?.(message);
      },
    },
    fps,
  );

  if (phase === 'recording') {
    callbacks.onProgress?.({
      progress: 0,
      turn: firstSample.turn,
      lastTurn: schedule.lastTurn,
      holding: firstSample.holding,
    });
  }

  if (phase === 'recording' && typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', onVisibilityChange);
  }

  const startedAt = now();
  const tick = () => {
    rafId = null;
    if (phase !== 'recording') return;
    if (typeof document !== 'undefined' && (document.hidden || document.visibilityState === 'hidden')) {
      abortWithError(FOREGROUND_RETRY_MESSAGE);
      return;
    }
    const elapsed = Math.max(0, now() - startedAt);
    const previewSample = turnAtElapsedMs(schedule, elapsed);
    if (previewSample.turn > lastDrawnTurn + 1) {
      abortWithError(FOREGROUND_RETRY_MESSAGE);
      return;
    }
    if (previewSample.holding && holdStartedAt === null) {
      if (schedule.finalHoldMs > 0 && elapsed >= schedule.totalDurationMs) {
        abortWithError(FOREGROUND_RETRY_MESSAGE);
        return;
      }
      holdStartedAt = elapsed;
    }
    const sample = renderAt(elapsed);
    lastDrawnTurn = Math.max(lastDrawnTurn, sample.turn);
    const holdElapsed = holdStartedAt !== null ? Math.max(0, elapsed - holdStartedAt) : 0;
    const progress =
      schedule.finalHoldMs > 0 && holdStartedAt !== null && schedule.totalDurationMs > 0
        ? Math.min(1, (schedule.bodyDurationMs + Math.min(schedule.finalHoldMs, holdElapsed)) / schedule.totalDurationMs)
        : sample.progress;
    callbacks.onProgress?.({
      progress,
      turn: sample.turn,
      lastTurn: schedule.lastTurn,
      holding: sample.holding,
    });
    const bodyDone = elapsed >= schedule.bodyDurationMs && lastDrawnTurn >= schedule.lastTurn;
    const holdDone =
      schedule.finalHoldMs <= 0
      || (holdStartedAt !== null && holdElapsed >= schedule.finalHoldMs);
    if (bodyDone && holdDone) {
      phase = 'finalizing';
      stopLoop();
      callbacks.onFinalizing?.();
      recorder.stop(schedule.lastTurn);
      return;
    }
    rafId = scheduleFrame(tick);
  };

  if (phase === 'recording') {
    rafId = scheduleFrame(tick);
  }

  return {
    cancel() {
      if (phase !== 'recording' && phase !== 'finalizing') return;
      phase = 'cancelling';
      stopLoop();
      recorder.cancel();
    },
  };
}
