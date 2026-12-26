import { useEffect, useMemo, useRef, useState } from 'react';
import { endTurn } from '../gameOutcome';
import { OBSERVER_SPEEDS, canStepBack, type ObserverPerspective, type ObserverSpeed } from '../observer';
import { useGame } from '../store';
import { empireOfPlayer } from '../empires';
import { playerColor } from '../theme';
import { isTimelapseRecordingSupported, startTimelapseRecording, type TimelapseRecorderHandle } from '../timelapseRecorder';
import { Tip } from './Tip';
import './observerBar.css';

type RecordingState =
  | { phase: 'idle' }
  | { phase: 'recording' }
  | { phase: 'finalizing' }
  | { phase: 'done'; filename: string }
  | { phase: 'error'; message: string };

export function ObserverBar() {
  const observer = useGame((s) => s.observer);
  const spectator = useGame((s) => s.spectator);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const set = useGame((s) => s.set);
  const togglePlay = useGame((s) => s.observerTogglePlay);
  const stepBack = useGame((s) => s.observerStepBack);
  const stepForward = useGame((s) => s.observerStepForward);
  const setSpeed = useGame((s) => s.observerSetSpeed);
  const setPerspective = useGame((s) => s.observerSetPerspective);
  const toggleCleanHud = useGame((s) => s.observerToggleCleanHud);
  const fitWorld = useGame((s) => s.observerFitWorld);
  const setSpectatorPerspective = useGame((s) => s.setSpectatorPerspective);

  const recorderRef = useRef<TimelapseRecorderHandle | null>(null);
  const recSeqRef = useRef(0);
  const recPhaseRef = useRef<RecordingState['phase']>('idle');
  const [recState, setRecState] = useState<RecordingState>({ phase: 'idle' });
  const canRecord = useMemo(() => isTimelapseRecordingSupported(), []);

  const setRec = (next: RecordingState) => {
    recPhaseRef.current = next.phase;
    setRecState(next);
  };

  const requestStopRecording = (endTurn?: number) => {
    const handle = recorderRef.current;
    if (!handle || recPhaseRef.current !== 'recording') return;
    setRec({ phase: 'finalizing' });
    handle.stop(endTurn);
  };

  // Stop recording cleanly if observer mode closes or component unmounts.
  useEffect(() => {
    if (!observer.active && recorderRef.current) {
      requestStopRecording(view?.turn);
    }
  }, [observer.active, view?.turn]);

  useEffect(() => () => {
    const handle = recorderRef.current;
    if (handle) {
      recSeqRef.current += 1;
      recorderRef.current = null;
      handle.stop();
    }
  }, []);

  // When a recorded match finishes, hold the final borders briefly then save the video.
  useEffect(() => {
    if (recState.phase !== 'recording' || !view?.finished) return;
    const endTurn = view.turn;
    const t = setTimeout(() => {
      requestStopRecording(endTurn);
    }, 1200);
    return () => clearTimeout(t);
  }, [recState.phase, view?.finished, view?.turn]);

  if (!view) return null;

  if (!observer.active) {
    if (!spectator.unlocked || view.finished) return null;
    const specValue = spectator.perspective === 'god' ? 'god' : String(spectator.perspective);
    const onSpecPerspectiveChange = (raw: string) => {
      const next: ObserverPerspective = raw === 'god' ? 'god' : Number(raw);
      setSpectatorPerspective(next);
    };
    return (
      <div className="observer-bar spectator-bar paper-grain" role="toolbar" aria-label="Spectator controls" data-testid="spectator-bar">
        <span className="spec-label">Spectating</span>
        <span className="obs-sep" aria-hidden="true" />
        <label className="obs-view-wrap">
          <span className="sr-only">View perspective</span>
          <select
            className="obs-select obs-perspective spec-perspective"
            aria-label="View perspective"
            value={specValue}
            onChange={(e) => onSpecPerspectiveChange(e.target.value)}
            data-testid="spectator-perspective"
          >
            <option value="god">God view</option>
            {view.players.map((p) => (
              <option key={p.id} value={String(p.id)}>
                {empireOfPlayer(view, p.id)}{p.alive ? '' : ' (eliminated)'}
              </option>
            ))}
          </select>
        </label>
      </div>
    );
  }

  const backEnabled = canStepBack(observer);
  const forwardDisabled = view.finished && observer.cursor >= observer.history.length - 1;
  const playDisabled = view.finished && observer.cursor >= observer.history.length - 1;
  const perspectiveValue = observer.perspective === 'god' ? 'god' : String(observer.perspective);

  const onPerspectiveChange = (raw: string) => {
    const next: ObserverPerspective = raw === 'god' ? 'god' : Number(raw);
    setPerspective(next);
  };

  const isRecording = recState.phase === 'recording';
  const isFinalizing = recState.phase === 'finalizing';
  const recActive = isRecording || isFinalizing;

  const toggleRecording = () => {
    if (recPhaseRef.current === 'finalizing') return;
    if (recPhaseRef.current === 'recording' && recorderRef.current) {
      requestStopRecording(view.turn);
      return;
    }
    const failRec = (message: string) => {
      setRec({ phase: 'error', message });
      set({ error: message });
    };
    const canvas = document.querySelector<HTMLCanvasElement>('canvas[data-game-map]');
    if (!canvas) {
      failRec('Map canvas is not ready to record.');
      return;
    }
    const seq = ++recSeqRef.current;
    let settled = false;
    try {
      const handle = startTimelapseRecording(canvas, view.turn, {
        onStop: (filename, bytes) => {
          if (recSeqRef.current !== seq) return;
          settled = true;
          recorderRef.current = null;
          if (bytes > 0) {
            setRec({ phase: 'done', filename });
          } else {
            failRec('No video was saved. Try again.');
          }
        },
        onCancel: () => {
          if (recSeqRef.current !== seq) return;
          settled = true;
          recorderRef.current = null;
          setRec({ phase: 'idle' });
        },
        onError: (msg) => {
          if (recSeqRef.current !== seq) return;
          settled = true;
          recorderRef.current = null;
          failRec(msg);
        },
      });
      if (!settled && recSeqRef.current === seq) {
        recorderRef.current = handle;
        setRec({ phase: 'recording' });
      }
    } catch (e) {
      if (recSeqRef.current !== seq) return;
      recorderRef.current = null;
      failRec(e instanceof Error ? e.message : 'Could not start timelapse recording.');
    }
  };

  const standings = observer.cleanHud
    ? [...view.players]
        .filter((p) => p.alive)
        .sort((a, b) => b.vp - a.vp || a.id - b.id)
        .slice(0, 4)
    : [];

  return (
    <>
      {observer.cleanHud && (
        <div className="obs-clean-pill paper-grain" data-testid="obs-clean-pill" aria-label="Timelapse summary">
          <span className="obs-clean-turn">Turn {endTurn(view)}</span>
          {standings.length > 0 && (
            <ul className="obs-clean-leaders">
              {standings.map((p) => (
                <li key={p.id} className="obs-clean-leader">
                  <span className="obs-clean-dot" style={{ background: playerColor(p.id) }} aria-hidden="true" />
                  <span className="obs-clean-name">{empireOfPlayer(view, p.id)}</span>
                  <span className="obs-clean-vp">{p.vp}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
      <div
        className={`observer-bar paper-grain${observer.cleanHud ? ' clean' : ''}`}
        role="toolbar"
        aria-label="Observer playback controls"
        data-testid="observer-bar"
      >
        <div className="obs-transport">
          <Tip hoverOnly placement="top" content="Step back 1 turn">
            <button
              type="button"
              className="btn quiet obs-btn"
              onClick={stepBack}
              disabled={!backEnabled}
              aria-label="Step back 1 turn"
              data-testid="obs-step-back"
            >
              <svg className="obs-icon" width="12" height="12" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true">
                <rect x="1.5" y="2" width="1.6" height="8" rx="0.4" />
                <polygon points="10.5,2 4.2,6 10.5,10" />
              </svg>
            </button>
          </Tip>
          <Tip hoverOnly placement="top" content={observer.playing ? 'Pause (Space)' : 'Play (Space)'}>
            <button
              type="button"
              className={`btn obs-btn obs-play${observer.playing ? '' : ' primary'}`}
              onClick={togglePlay}
              disabled={playDisabled}
              aria-label={observer.playing ? 'Pause' : 'Play'}
              aria-pressed={observer.playing}
              data-testid="obs-play-pause"
            >
              {observer.playing ? (
                <svg className="obs-icon" width="12" height="12" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true">
                  <rect x="2.2" y="2" width="2.6" height="8" rx="0.5" />
                  <rect x="7.2" y="2" width="2.6" height="8" rx="0.5" />
                </svg>
              ) : (
                <svg className="obs-icon" width="12" height="12" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true">
                  <polygon points="2.5,1.8 10.5,6 2.5,10.2" />
                </svg>
              )}
            </button>
          </Tip>
          <Tip hoverOnly placement="top" content="Step forward 1 turn">
            <button
              type="button"
              className="btn quiet obs-btn"
              onClick={stepForward}
              disabled={forwardDisabled}
              aria-label="Step forward 1 turn"
              data-testid="obs-step-forward"
            >
              <svg className="obs-icon" width="12" height="12" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true">
                <polygon points="1.5,2 7.8,6 1.5,10" />
                <rect x="8.9" y="2" width="1.6" height="8" rx="0.4" />
              </svg>
            </button>
          </Tip>
        </div>

        <span className="obs-sep" aria-hidden="true" />

        <label className="obs-speed-wrap">
          <span className="sr-only">Playback speed</span>
          <select
            className="obs-select obs-speed"
            aria-label="Playback speed"
            value={observer.speed}
            onChange={(e) => setSpeed(Number(e.target.value) as ObserverSpeed)}
            data-testid="obs-speed"
          >
            {OBSERVER_SPEEDS.map((spd) => (
              <option key={spd} value={spd}>{spd}×</option>
            ))}
          </select>
        </label>

        <span className="obs-sep" aria-hidden="true" />

        <label className="obs-view-wrap">
          <span className="sr-only">View perspective</span>
          <select
            className="obs-select obs-perspective"
            aria-label="View perspective"
            value={perspectiveValue}
            onChange={(e) => onPerspectiveChange(e.target.value)}
            data-testid="obs-perspective"
          >
            <option value="god">God view</option>
            {view.players.map((p) => (
              <option key={p.id} value={String(p.id)}>
                {empireOfPlayer(view, p.id)}{p.alive ? '' : ' (eliminated)'}
              </option>
            ))}
          </select>
        </label>

        <span className="obs-sep" aria-hidden="true" />

        <Tip hoverOnly placement="top" content="Fit entire map (F)">
          <button
            type="button"
            className="btn quiet obs-btn"
            onClick={fitWorld}
            aria-label="Fit entire map"
            data-testid="obs-fit-world"
          >
            Fit
          </button>
        </Tip>

        <Tip hoverOnly placement="top" content={observer.cleanHud ? 'Show panels (H)' : 'Hide panels (H)'}>
          <button
            type="button"
            className={`btn quiet obs-btn${observer.cleanHud ? ' active' : ''}`}
            onClick={toggleCleanHud}
            aria-label={observer.cleanHud ? 'Show panels' : 'Hide panels'}
            aria-pressed={observer.cleanHud}
            data-testid="obs-clean-hud"
          >
            Clean
          </button>
        </Tip>

        {canRecord && (
          <Tip hoverOnly placement="top" content={recActive ? 'Stop recording and save video' : 'Record a map video'}>
            <button
              type="button"
              className={`btn quiet obs-btn obs-rec${recActive ? ' recording' : ''}`}
              onClick={toggleRecording}
              disabled={isFinalizing}
              aria-label={recActive ? 'Stop recording' : 'Record map video'}
              aria-pressed={recActive}
              data-testid="obs-record"
              data-rec-phase={recState.phase}
            >
              <span className="obs-rec-dot" aria-hidden="true" />
              {recActive ? 'Stop' : 'Rec'}
            </button>
          </Tip>
        )}
      </div>
    </>
  );
}
