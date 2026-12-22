import { useEffect, useMemo, useRef, useState } from 'react';
import { endTurn } from '../gameOutcome';
import { OBSERVER_SPEEDS, canStepBack, type ObserverPerspective, type ObserverSpeed } from '../observer';
import { useGame } from '../store';
import { empireOfPlayer } from '../empires';
import { playerColor } from '../theme';
import { isTimelapseRecordingSupported, startTimelapseRecording, type TimelapseRecorderHandle } from '../timelapseRecorder';
import { Tip } from './Tip';
import './observerBar.css';

export function ObserverBar() {
  const observer = useGame((s) => s.observer);
  const spectator = useGame((s) => s.spectator);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const report = useGame((s) => s.report);
  const reportOpen = useGame((s) => s.reportOpen);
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
  const stoppingRef = useRef(false);
  const [recording, setRecording] = useState(false);
  const [stopping, setStopping] = useState(false);
  const canRecord = useMemo(() => isTimelapseRecordingSupported(), []);

  const requestStopRecording = (endTurn?: number) => {
    if (!recorderRef.current || stoppingRef.current) return;
    stoppingRef.current = true;
    setStopping(true);
    recorderRef.current.stop(endTurn);
  };

  // Stop recording cleanly if observer mode closes or component unmounts.
  useEffect(() => {
    if (!observer.active && recorderRef.current) {
      requestStopRecording(view?.turn);
    }
  }, [observer.active, view?.turn]);

  useEffect(() => () => {
    if (recorderRef.current) {
      recorderRef.current.stop();
    }
  }, []);

  // When a recorded match finishes, hold the final borders briefly then save the video.
  useEffect(() => {
    if (!recording || !view?.finished) return;
    const endTurn = view.turn;
    const t = setTimeout(() => {
      requestStopRecording(endTurn);
    }, 1200);
    return () => clearTimeout(t);
  }, [recording, view?.finished, view?.turn]);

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
            <option value="god">All Empires (Full Map)</option>
            {view.players.map((p) => (
              <option key={p.id} value={String(p.id)}>
                {empireOfPlayer(view, p.id)}{p.alive ? '' : ' (eliminated)'}
              </option>
            ))}
          </select>
        </label>
        {report && (
          <>
            <span className="obs-sep" aria-hidden="true" />
            <button
              type="button"
              className={`btn quiet obs-btn${reportOpen ? ' active' : ''}`}
              onClick={() => set({ reportOpen: !reportOpen })}
              aria-pressed={reportOpen}
              data-testid="spectator-events"
            >
              Events
            </button>
          </>
        )}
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

  const toggleRecording = () => {
    if (stoppingRef.current) return;
    if (recorderRef.current) {
      requestStopRecording(view.turn);
      return;
    }
    const canvas = document.querySelector<HTMLCanvasElement>('canvas[data-game-map]');
    if (!canvas) {
      set({ error: 'Map canvas is not ready to record.' });
      return;
    }
    try {
      let handle: TimelapseRecorderHandle | null = null;
      handle = startTimelapseRecording(canvas, view.turn, {
        onStop: () => {
          if (recorderRef.current !== handle) return;
          recorderRef.current = null;
          stoppingRef.current = false;
          setRecording(false);
          setStopping(false);
        },
        onError: (msg) => {
          if (recorderRef.current !== handle) return;
          recorderRef.current = null;
          stoppingRef.current = false;
          setRecording(false);
          setStopping(false);
          set({ error: msg });
        },
      });
      recorderRef.current = handle;
      setRecording(true);
    } catch (e) {
      set({ error: e instanceof Error ? e.message : 'Could not start timelapse recording.' });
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
          <Tip hoverOnly placement="top" content={recording ? 'Stop recording and save video' : 'Record a map video'}>
            <button
              type="button"
              className={`btn quiet obs-btn obs-rec${recording ? ' recording' : ''}`}
              onClick={toggleRecording}
              disabled={stopping}
              aria-label={recording ? 'Stop recording' : 'Record map video'}
              aria-pressed={recording}
              data-testid="obs-record"
            >
              <span className="obs-rec-dot" aria-hidden="true" />
              {recording ? 'Stop' : 'Rec'}
            </button>
          </Tip>
        )}
      </div>
    </>
  );
}
