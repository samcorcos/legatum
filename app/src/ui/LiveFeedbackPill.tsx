import { useEffect, useRef, useState } from 'react';
import {
  INITIAL_LIVE_FEEDBACK_SNAPSHOT,
  createLiveFeedbackController,
  makeFeedbackEntry,
  type LiveFeedbackController,
  type LiveFeedbackFocus,
  type LiveFeedbackSnapshot,
} from '../liveFeedback';
import { useGame } from '../store';
import { usePhoneLayout } from './usePhoneLayout';
import './liveFeedback.css';

function currentFocus(): LiveFeedbackFocus | undefined {
  const s = useGame.getState();
  const v = s.views?.[s.seat];
  const focus: LiveFeedbackFocus = {};
  if (s.techOpen) focus.panel = 'tech';
  else if (s.reportOpen) focus.panel = 'report';
  else if (s.citiesOpen) focus.panel = 'cities';
  else if (s.diplomacyOpen) focus.panel = s.diplomacyTeam !== null ? `diplomacy:${s.diplomacyTeam}` : 'diplomacy';
  else if (s.selection?.kind === 'unit') {
    focus.selection = `unit:${s.selection.id}`;
    focus.panel = 'unit';
    const u = v?.units.find((x) => x.id === s.selection!.id);
    if (u) focus.hex = [u.pos.q, u.pos.r];
  } else if (s.selection?.kind === 'city') {
    focus.selection = `city:${s.selection.id}`;
    focus.panel = 'city';
    const c = v?.cities.find((x) => x.id === s.selection!.id);
    if (c) focus.hex = [c.pos.q, c.pos.r];
  } else if (s.selection?.kind === 'air') {
    focus.selection = `air:${s.selection.id}`;
    focus.panel = 'air';
  }
  return Object.keys(focus).length ? focus : undefined;
}

const keepMapFocus = (e: React.MouseEvent) => e.preventDefault();

/**
 * Unmistakable, non-intrusive HUD pill shown only when opt-in Live Game Feedback is enabled (#1888).
 * Red dot is driven strictly by Web Speech onstart/onend/onerror; 3-bar indicator animates on
 * onspeechstart/onspeechend; buttons never steal keyboard focus or hotkeys.
 */
export function LiveFeedbackPill() {
  const phone = usePhoneLayout();
  const enabled = useGame((s) => s.liveFeedbackEnabled);
  const consented = useGame((s) => s.liveFeedbackConsented);
  const entries = useGame((s) => s.liveFeedback);
  const setEnabled = useGame((s) => s.setLiveFeedbackEnabled);
  const setConsented = useGame((s) => s.setLiveFeedbackConsented);
  const addEntry = useGame((s) => s.addLiveFeedback);
  const deleteLast = useGame((s) => s.deleteLastLiveFeedback);
  const [snap, setSnap] = useState<LiveFeedbackSnapshot>(INITIAL_LIVE_FEEDBACK_SNAPSHOT);
  const ctrlRef = useRef<LiveFeedbackController | null>(null);

  const createController = () => {
    const ctrl = createLiveFeedbackController({
      onState: setSnap,
      onFinalText: (text) => {
        const s = useGame.getState();
        const turn = s.views?.[s.seat]?.turn ?? 0;
        const entry = makeFeedbackEntry(turn, text, currentFocus());
        if (entry) addEntry(entry);
      },
    });
    ctrl.setHidden(document.visibilityState === 'hidden');
    return ctrl;
  };

  useEffect(() => {
    if (phone || !enabled || !consented) {
      ctrlRef.current?.stop();
      ctrlRef.current = null;
      setSnap(INITIAL_LIVE_FEEDBACK_SNAPSHOT);
      return;
    }
    let ctrl = ctrlRef.current;
    if (!ctrl) {
      ctrl = createController();
      ctrlRef.current = ctrl;
      ctrl.start();
    }

    const onVisibility = () => ctrl.setHidden(document.visibilityState === 'hidden');
    onVisibility();
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      ctrl.stop();
      if (ctrlRef.current === ctrl) ctrlRef.current = null;
    };
  }, [phone, enabled, consented, addEntry]);

  if (phone || !enabled) return null;

  if (!consented) {
    const startWithGesture = () => {
      if (!ctrlRef.current) {
        const ctrl = createController();
        ctrlRef.current = ctrl;
        ctrl.start();
      }
      setConsented(true);
    };
    return (
      <aside className="lf-pill lf-consent" data-testid="live-feedback-pill" data-status="consent" aria-label="Live game feedback consent">
        <span className="lf-consent-text">
          Your browser’s speech service turns your voice into text (in Chrome, audio goes to Google). Legatum uploads only the text. Nearby voices can be picked up.
        </span>
        <span className="lf-controls">
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus} onClick={startWithGesture}>
            Start listening
          </button>
          <button type="button" className="lf-btn quiet" tabIndex={-1} onMouseDown={keepMapFocus} onClick={() => setEnabled(false)}>
            Cancel
          </button>
        </span>
      </aside>
    );
  }

  const last = entries.length ? entries[entries.length - 1] : null;
  const listening = snap.status === 'listening';
  const paused = snap.status === 'paused';
  const errored = snap.status === 'error';
  const offline = snap.status === 'restarting' && snap.offlineSince !== null;
  const dotClass = listening ? 'live' : errored || offline ? 'err' : 'paused';

  let caption = snap.interim || (last ? `T${last.turn} · ${last.text}` : 'Listening — speak anytime');
  if (errored) caption = snap.error ?? 'Speech stopped';
  else if (paused) caption = 'Paused';
  else if (snap.status === 'restarting') {
    if (snap.offlineSince === null) caption = 'Reconnecting…';
    else {
      const since = new Date(snap.offlineSince).toTimeString().slice(0, 5);
      caption = `Speech service offline since ${since} · retrying`;
    }
  } else if (snap.status === 'starting') caption = 'Starting mic…';
  else if (snap.recoveredMinutes !== null) caption = `Back · offline ${snap.recoveredMinutes} min`;

  const dotLabel = listening ? 'Recording live feedback' : errored || offline ? 'Mic stopped' : paused ? 'Live feedback paused' : 'Connecting microphone';

  return (
    <aside className="lf-pill" data-testid="live-feedback-pill" data-status={snap.status} aria-label="Live game feedback">
      <span className={`lf-dot ${dotClass}`} title={dotLabel} aria-hidden="true" />
      <span className={`lf-bars${listening && snap.speaking ? ' speaking' : ''}`} aria-hidden="true">
        <i /><i /><i />
      </span>
      <span className={`lf-caption${snap.interim ? ' interim' : ''}${errored || offline ? ' err' : ''}`} data-testid="live-feedback-caption" title={caption}>
        {caption}
      </span>
      <span className="lf-controls">
        {errored ? (
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus} onClick={() => ctrlRef.current?.retry()}>
            Retry
          </button>
        ) : (
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus}
            onClick={() => (paused ? ctrlRef.current?.resume() : ctrlRef.current?.pause())}>
            {paused ? 'Resume' : 'Pause'}
          </button>
        )}
        {last && (
          <button type="button" className="lf-btn quiet" tabIndex={-1} onMouseDown={keepMapFocus}
            onClick={() => deleteLast()} title="Delete last captured line">
            Delete last
          </button>
        )}
      </span>
    </aside>
  );
}
