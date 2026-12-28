// Post-Game Map Replay tab: animated Civ-style border timelapse synced with the game chronicle.
// Renders the full world terrain, colored empire territories + crisp borders, city markers, and
// original capital stars from Turn 1 to the final turn with Play/Pause, speed toggle, turn scrubber,
// and an interactive live Chronicle feed.
import { coarsePointer } from './useCoarsePointer';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { ERA_NAMES } from '../data';
import { drawReplayTerrain, drawReplayTurn, minimapLayout, replayCityNear } from '../mapReplayDraw';
import { reconstructTurn, replayChronicleUpTo, replayTerrain } from '../mapReplay';
import { eraAt, type PostGame } from '../postgame';
import {
  canExportReplay,
  exportReplayVideo,
  type ExportProgress,
  type ReplayExportHandle,
} from '../replayExporter';
import { playerColor } from '../theme';
import { isTimelapseRecordingSupported } from '../timelapseRecorder';
import type { PlayerId, PlayerView } from '../types';
import { Amounts } from './Amounts';
import { PortraitRoundel } from './premium';
import { RingMedallion } from './ringMedallion';
import { useReducedMotion } from './useReducedMotion';

type Speed = 1 | 2 | 4;
const SPEEDS: Speed[] = [1, 2, 4];
const STEP_MS: Record<Speed, number> = { 1: 220, 2: 110, 4: 50 };

type ExportState =
  | { phase: 'idle' }
  | { phase: 'recording'; progress: ExportProgress }
  | { phase: 'finalizing' }
  | { phase: 'done'; message: string }
  | { phase: 'error'; message: string };

export function MapReplay({
  pg,
  view,
  focus,
  onFocus,
}: {
  pg: PostGame;
  view: PlayerView;
  focus: PlayerId | null;
  onFocus(id: PlayerId | null): void;
}) {
  const motionOff = useReducedMotion();
  const [turn, setTurn] = useState(pg.firstTurn);
  const [playing, setPlaying] = useState(() => !motionOff && pg.lastTurn > pg.firstTurn);
  const [speed, setSpeed] = useState<Speed>(1);
  const [dpr, setDpr] = useState(() => Math.min(2, globalThis.devicePixelRatio || 1));
  const [boxSize, setBoxSize] = useState({ w: 560, h: 320 });
  const [pointer, setPointer] = useState<{ x: number; y: number } | null>(null);
  const [exportState, setExportState] = useState<ExportState>({ phase: 'idle' });
  const exporting = exportState.phase === 'recording' || exportState.phase === 'finalizing';
  const exportStatus = exportState.phase === 'done' || exportState.phase === 'error' ? exportState.message : null;

  const stageRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const exportRef = useRef<ReplayExportHandle | null>(null);
  const exportSeqRef = useRef(0);
  const motionOffRef = useRef(motionOff);
  motionOffRef.current = motionOff;

  // Tie replay reset, visible export progress/status reset, and recorder cancellation to the same
  // `[view, pg]` lifecycle so replacing a replay with the same turn range never leaves stale progress UI.
  useEffect(() => {
    setTurn(pg.firstTurn);
    setPlaying(!motionOffRef.current && pg.lastTurn > pg.firstTurn);
    setPointer(null);
    setExportState({ phase: 'idle' });
    return () => {
      exportSeqRef.current += 1;
      exportRef.current?.cancel();
      exportRef.current = null;
    };
  }, [view, pg]);

  // Changing reduced-motion preference pauses live preview playback without cancelling or hiding an active export.
  useEffect(() => {
    if (motionOff) setPlaying(false);
  }, [motionOff]);

  useEffect(() => {
    const media = matchMedia(`(resolution: ${dpr}dppx)`);
    const update = () => setDpr(Math.min(2, globalThis.devicePixelRatio || 1));
    media.addEventListener?.('change', update);
    return () => media.removeEventListener?.('change', update);
  }, [dpr]);

  useLayoutEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const measure = () => {
      const w = Math.max(220, Math.floor(el.clientWidth - 12));
      const h = Math.max(160, Math.floor(el.clientHeight - 12));
      setBoxSize((prev) => (prev.w === w && prev.h === h ? prev : { w, h }));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Playback timer: advances 1 turn per tick and pauses cleanly at the final turn or during video export.
  useEffect(() => {
    if (!playing || exporting) return;
    const id = window.setInterval(() => {
      setTurn((prev) => {
        if (prev >= pg.lastTurn) {
          setPlaying(false);
          return pg.lastTurn;
        }
        const next = prev + 1;
        if (next >= pg.lastTurn) setPlaying(false);
        return next;
      });
    }, STEP_MS[speed]);
    return () => window.clearInterval(id);
  }, [playing, exporting, speed, pg.lastTurn]);

  const terrain = useMemo(() => replayTerrain(view), [view]);
  const layout = useMemo(
    () => minimapLayout(view, boxSize.w, boxSize.h),
    [view.width, view.height, boxSize.w, boxSize.h], // eslint-disable-line react-hooks/exhaustive-deps
  );

  // Cache static terrain offscreen canvas; only rebuilt when layout or DPR changes.
  const baseCanvas = useMemo(() => {
    const c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(layout.w * dpr));
    c.height = Math.max(1, Math.round(layout.h * dpr));
    const ctx = c.getContext('2d');
    if (ctx) drawReplayTerrain(ctx, view.width, terrain, layout, dpr);
    return c;
  }, [view.width, terrain, layout, dpr]);

  const turnState = useMemo(() => reconstructTurn(view, turn), [view, turn]);

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext('2d');
    if (!canvas || !ctx) return;
    drawReplayTurn(ctx, baseCanvas, view.width, view.height, turnState, layout, dpr, focus, motionOff);
  }, [baseCanvas, view.width, view.height, turnState, layout, dpr, focus, motionOff]);

  const eraNum = eraAt(pg.eras, turn);
  const eraName = ERA_NAMES[eraNum - 1] ?? `Era ${eraNum}`;
  const eraLabel = /\b(Age|Era)$/i.test(eraName) ? eraName : `${eraName} era`;
  const feed = useMemo(() => replayChronicleUpTo(pg.timeline, turn), [pg.timeline, turn]);
  const timelineIndex = useMemo(() => new Map(pg.timeline.map((ev, i) => [ev, i])), [pg.timeline]);
  const empireById = useMemo(() => new Map(pg.empires.map((e) => [e.id, e])), [pg.empires]);

  const tip = useMemo(() => {
    if (!pointer) return null;
    const hit = replayCityNear(turnState.cities, view.width, layout, pointer.x, pointer.y);
    if (!hit) return null;
    const emp = empireById.get(hit.city.owner);
    return {
      city: hit.city.name,
      owner: emp?.label ?? `Empire ${hit.city.owner + 1}`,
      capital: hit.city.capital,
      x: hit.x,
      y: hit.y,
    };
  }, [pointer, turnState.cities, view.width, layout, empireById]);

  const atEnd = turn >= pg.lastTurn;
  const togglePlay = () => {
    if (exporting) return;
    if (playing) {
      setPlaying(false);
    } else {
      if (atEnd) setTurn(pg.firstTurn);
      setPlaying(true);
    }
  };
  const stepBy = (delta: number) => {
    if (exporting) return;
    setPlaying(false);
    setTurn((t) => Math.max(pg.firstTurn, Math.min(pg.lastTurn, t + delta)));
  };
  const jumpTo = (target: number) => {
    if (exporting) return;
    setPlaying(false);
    setTurn(Math.max(pg.firstTurn, Math.min(pg.lastTurn, target)));
  };

  const canExport = useMemo(
    () => isTimelapseRecordingSupported() && canExportReplay(view, pg),
    [view, pg],
  );
  const startExport = () => {
    if (exportRef.current || exporting || !canExport) return;
    setPlaying(false);
    const seq = ++exportSeqRef.current;
    let settled = false;
    setExportState({
      phase: 'recording',
      progress: { progress: 0, turn: pg.firstTurn, lastTurn: pg.lastTurn, holding: false },
    });
    try {
      const handle = exportReplayVideo(
        view,
        pg,
        {
          onProgress: (p) => {
            if (exportSeqRef.current !== seq) return;
            setExportState({ phase: 'recording', progress: p });
          },
          onFinalizing: () => {
            if (exportSeqRef.current !== seq) return;
            setExportState({ phase: 'finalizing' });
          },
          onComplete: (filename, bytes) => {
            if (exportSeqRef.current !== seq) return;
            settled = true;
            exportRef.current = null;
            setExportState(
              bytes > 0
                ? { phase: 'done', message: `Saved ${filename}` }
                : { phase: 'error', message: 'No video was saved. Try again.' },
            );
          },
          onCancel: () => {
            if (exportSeqRef.current !== seq) return;
            settled = true;
            exportRef.current = null;
            setExportState({ phase: 'idle' });
          },
          onError: (message) => {
            if (exportSeqRef.current !== seq) return;
            settled = true;
            exportRef.current = null;
            setExportState({ phase: 'error', message });
          },
        },
        { focus, reduceMotion: motionOff },
      );
      if (!settled && exportSeqRef.current === seq) {
        exportRef.current = handle;
      }
    } catch (err) {
      if (exportSeqRef.current !== seq) return;
      exportRef.current = null;
      setExportState({
        phase: 'error',
        message: err instanceof Error ? err.message : 'Could not export the replay video.',
      });
    }
  };
  const cancelExport = () => {
    exportSeqRef.current += 1;
    const handle = exportRef.current;
    exportRef.current = null;
    handle?.cancel();
    setExportState({ phase: 'idle' });
  };

  return (
    <div className="pg-tab pg-replay" role="tabpanel" aria-label="Map replay" data-testid="map-replay">
      <div className="mr-stage">
        <div className="mr-map-col">
          <div className="mr-header">
            <div className="mr-badge" aria-live="polite" data-testid="replay-turn-readout">
              <strong>Turn {turn}</strong>
              <span className="mr-badge-sep" aria-hidden="true">/</span>
              <span>{pg.lastTurn}</span>
              <span className="mr-badge-dot" aria-hidden="true">·</span>
              <span className="mr-badge-era">{eraLabel}</span>
            </div>
            <div className="mr-key-legend" aria-hidden="true">
              <span className="mr-kl-item"><i className="mr-kl-cap" />Capital</span>
              <span className="mr-kl-item"><i className="mr-kl-city" />City</span>
            </div>
          </div>
          <div className="mr-canvas-box" ref={stageRef}>
            <div className="mr-canvas-wrap" style={{ width: layout.w, height: layout.h }}>
              <canvas
                ref={canvasRef}
                className="mr-canvas"
                data-testid="map-replay-canvas"
                role="img"
                aria-label={`World map at turn ${turn} of ${pg.lastTurn} (${eraLabel})`}
                width={Math.max(1, Math.round(layout.w * dpr))}
                height={Math.max(1, Math.round(layout.h * dpr))}
                style={{ width: layout.w, height: layout.h }}
                onPointerMove={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect();
                  const x = e.clientX - rect.left;
                  const y = e.clientY - rect.top;
                  setPointer((prev) => (prev && prev.x === x && prev.y === y ? prev : { x, y }));
                }}
                onPointerLeave={() => setPointer(null)}
              />
              {tip && (
                <div className="mr-tip" aria-hidden="true" style={{ left: tip.x, top: tip.y }}>
                  <b>{tip.city}</b>
                  <span>{tip.owner}{tip.capital ? ' · Capital' : ''}</span>
                </div>
              )}
            </div>
          </div>

          <div className="mr-controls" aria-label="Replay playback controls">
            <button
              type="button"
              className="btn mr-play"
              data-testid="replay-play-btn"
              onClick={togglePlay}
              disabled={exporting}
              aria-label={playing ? 'Pause replay' : atEnd ? 'Replay from start' : 'Play replay'}
            >
              {playing ? '❚❚ Pause' : atEnd ? '↺ Replay' : '▶ Play'}
            </button>
            <div className="mr-steps">
              <button
                type="button"
                className="btn quiet mr-step"
                onClick={() => stepBy(-1)}
                disabled={exporting || turn <= pg.firstTurn}
                aria-label="Previous turn"
                title="Previous turn"
              >
                ‹
              </button>
              <button
                type="button"
                className="btn quiet mr-step"
                onClick={() => stepBy(1)}
                disabled={exporting || turn >= pg.lastTurn}
                aria-label="Next turn"
                title="Next turn"
              >
                ›
              </button>
            </div>
            <input
              type="range"
              className="mr-scrubber"
              data-testid="replay-scrubber"
              aria-label="Replay turn"
              min={pg.firstTurn}
              max={pg.lastTurn}
              value={turn}
              disabled={exporting}
              onChange={(e) => jumpTo(Number(e.target.value))}
            />
            <div
              className="mr-speeds"
              role="radiogroup"
              aria-label="Playback speed"
              onKeyDown={(e) => {
                if (exporting) return;
                const step = ['ArrowRight', 'ArrowDown'].includes(e.key)
                  ? 1
                  : ['ArrowLeft', 'ArrowUp'].includes(e.key)
                    ? -1
                    : 0;
                if (!step && e.key !== 'Home' && e.key !== 'End') return;
                e.preventDefault();
                const idx = e.key === 'Home'
                  ? 0
                  : e.key === 'End'
                    ? SPEEDS.length - 1
                    : (SPEEDS.indexOf(speed) + step + SPEEDS.length) % SPEEDS.length;
                const nextSpeed = SPEEDS[idx];
                if (nextSpeed !== undefined) setSpeed(nextSpeed);
                e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="radio"]')[idx]?.focus();
              }}
            >
              {SPEEDS.map((s) => (
                <button
                  key={s}
                  type="button"
                  role="radio"
                  aria-checked={speed === s}
                  tabIndex={speed === s ? 0 : -1}
                  disabled={exporting}
                  className={`pg-seg mr-speed ${speed === s ? 'on' : ''}`}
                  onClick={() => setSpeed(s)}
                >
                  {s}×
                </button>
              ))}
            </div>
            {canExport && (
              exporting ? (
                <div className="mr-export-live" role="status" aria-live="polite" data-testid="replay-export-progress" data-export-phase={exportState.phase}>
                  <span className="mr-export-pct">
                    {exportState.phase === 'finalizing'
                      ? 'Finalizing…'
                      : `Exporting ${Math.round(exportState.progress.progress * 100)}%`}
                  </span>
                  <button
                    type="button"
                    className="btn quiet mr-export-cancel"
                    data-testid="replay-export-cancel"
                    onClick={cancelExport}
                  >
                    Cancel
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  className="btn quiet mr-export-btn"
                  data-testid="replay-export-btn"
                  onClick={startExport}
                  title="Export a 16:9 replay video with Turn standings and Chronicle ticker"
                >
                  Download video
                </button>
              )
            )}
          </div>
        </div>

        <aside className="mr-side" aria-label="Synchronized chronicle and empires">
          <div className="mr-feed-head">
            <h3>Chronicle</h3>
            <span className="pg-count">{feed.length} events</span>
          </div>
          <div className="mr-feed" tabIndex={0} aria-label="Landmark events up to this turn" data-testid="replay-chronicle">
            {feed.length ? (
              <ol>
                {feed.map((ev) => {
                  const isNow = ev.turn === turn;
                  const stableKey = timelineIndex.get(ev) ?? `${ev.turn}-${ev.icon}-${ev.text}`;
                  return (
                    <li key={stableKey} className={`mr-ev ${ev.tone} ${isNow ? 'now' : ''}`}>
                      <button
                        type="button"
                        className="mr-ev-btn"
                        disabled={exporting}
                        onClick={() => jumpTo(ev.turn)}
                        title={`Jump to turn ${ev.turn}`}
                      >
                        <span className="pg-turn">T{ev.turn}</span>
                        <RingMedallion
                          icon={ev.icon}
                          tone={ev.tone === 'mine' ? 'gilt' : ev.tone === 'against' ? 'bad' : 'neutral'}
                          size={20}
                        />
                        <span className="mr-ev-text"><Amounts text={ev.text} /></span>
                      </button>
                    </li>
                  );
                })}
              </ol>
            ) : (
              <p className="pg-empty">No landmark events yet.</p>
            )}
          </div>

          <ul className="mr-empires" aria-label="Empires at this turn">
            {pg.empires.map((e) => {
              const tiles = turnState.tileCounts.get(e.id) ?? 0;
              const cities = turnState.cityCounts.get(e.id) ?? 0;
              const fallenNow = e.fell !== undefined && turn >= e.fell;
              return (
                <li key={e.id}>
                  <button
                    type="button"
                    className={`pg-key mr-emp ${e.mine ? 'mine' : ''} ${focus === e.id ? 'on' : ''} ${focus !== null && focus !== e.id ? 'dim' : ''} ${fallenNow ? 'fallen' : ''}`}
                    aria-pressed={focus === e.id}
                    onClick={() => onFocus(focus === e.id ? null : e.id)}
                    title={`${e.name}: ${cities} ${cities === 1 ? 'city' : 'cities'}, ${tiles} tiles on turn ${turn}`}
                  >
                    <i style={{ background: e.ink }} />
                    <PortraitRoundel faction={e.faction} size={18} color={playerColor(e.id)} fallen={fallenNow} />
                    <span className="pg-key-name">{e.label}</span>
                    <b>{tiles}</b>
                  </button>
                </li>
              );
            })}
          </ul>
        </aside>
      </div>
      <p className="pg-note">
        {exportStatus ? (
          <span className="mr-export-status" role="status" data-testid="replay-export-status">{exportStatus}</span>
        ) : (
          coarsePointer() ? 'Borders and cities turn by turn. Tap any chronicle entry to jump to that turn, or tap an empire to pick out its territory.' : 'Borders and cities turn by turn. Click any chronicle entry to jump to that turn, or click an empire on the right to pick out its territory.'
        )}
      </p>
    </div>
  );
}
