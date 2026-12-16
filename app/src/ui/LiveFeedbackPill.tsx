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
import { feel } from '../feel';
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

/** A dropped speech service is heard once it has lasted this long (shorter blips recover unheard)... */
export const OFFLINE_ALERT_AFTER_MS = 10_000;
/** ...and again this often while it stays down, since the player is looking at the map, not the pill. */
export const OFFLINE_ALERT_REPEAT_MS = 5 * 60_000;

/** "14:32" in the player's own clock. */
const clockTime = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
/** "8 min", or "1 h 5 min" for a long gap. */
export function gapWords(ms: number): string {
  const min = Math.max(1, Math.round(ms / 60_000));
  return min < 60 ? `${min} min` : `${Math.floor(min / 60)} h${min % 60 ? ` ${min % 60} min` : ''}`;
}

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
  // Paused by hiding the tab (not by the player), so showing it again resumes.
  const autoPausedRef = useRef(false);
  const statusRef = useRef(snap.status);
  statusRef.current = snap.status;

  const createController = () =>
    createLiveFeedbackController({
      onState: setSnap,
      onFinalText: (text) => {
        const s = useGame.getState();
        const turn = s.views?.[s.seat]?.turn ?? 0;
        const entry = makeFeedbackEntry(turn, text, currentFocus());
        if (entry) addEntry(entry);
      },
    });

  useEffect(() => {
    if (phone || !enabled || !consented) {
      ctrlRef.current?.stop();
      ctrlRef.current = null;
      setSnap(INITIAL_LIVE_FEEDBACK_SNAPSHOT);
      return;
    }
    let ctrl = ctrlRef.current;
    // Mounted in a hidden tab: wait until it is shown, then start once.
    let startWhenVisible = false;
    if (!ctrl) {
      ctrl = createController();
      ctrlRef.current = ctrl;
      if (document.visibilityState === 'hidden') startWhenVisible = true;
      else ctrl.start();
    }

    const onVisibility = () => {
      if (startWhenVisible) {
        if (document.visibilityState === 'hidden') return;
        startWhenVisible = false;
        ctrl.start();
      } else if (document.visibilityState === 'hidden') {
        if (statusRef.current !== 'paused' && statusRef.current !== 'error') {
          autoPausedRef.current = true;
          ctrl.pause();
        }
      } else if (autoPausedRef.current) {
        autoPausedRef.current = false;
        ctrl.resume();
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      ctrl.stop();
      if (ctrlRef.current === ctrl) ctrlRef.current = null;
    };
  }, [phone, enabled, consented, addEntry]);

  // Heard as well as seen: the player narrates while looking at the map, so a stopped mic must make a sound.
  const offlineSince = snap.status === 'paused' || snap.status === 'error' ? null : snap.offlineSince;
  const stopped = snap.status === 'error';
  useEffect(() => {
    if (stopped) feel.warning();
  }, [stopped]);
  useEffect(() => {
    if (offlineSince === null) return;
    let repeat: ReturnType<typeof setInterval> | null = null;
    const first = setTimeout(() => {
      feel.warning();
      repeat = setInterval(() => feel.warning(), OFFLINE_ALERT_REPEAT_MS);
    }, Math.max(0, offlineSince + OFFLINE_ALERT_AFTER_MS - Date.now()));
    return () => {
      clearTimeout(first);
      if (repeat !== null) clearInterval(repeat);
    };
  }, [offlineSince]);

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
  const offline = snap.offlineSince !== null && !paused && !errored;
  const dotClass = listening && !offline ? 'live' : errored || offline ? 'err' : 'paused';

  const caption = errored
    ? (snap.error ?? 'Speech stopped')
    : paused
      ? 'Paused'
      : offline
        ? `Speech offline since ${clockTime(snap.offlineSince!)} · retrying`
      : snap.status === 'restarting'
        ? 'Reconnecting…'
        : snap.status === 'starting'
          ? 'Starting mic…'
          : snap.interim
            ? snap.interim
            : snap.lastGapMs !== null
              ? `Back · ${gapWords(snap.lastGapMs)} not recorded`
            : last
              ? `T${last.turn} · ${last.text}`
              : 'Listening — speak anytime';

  const dotLabel = offline ? 'Not recording: speech service offline' : listening ? 'Recording live feedback' : errored ? 'Mic stopped' : paused ? 'Live feedback paused' : 'Connecting microphone';

  return (
    <aside className={`lf-pill${offline || errored ? ' attention' : ''}`} data-testid="live-feedback-pill" data-status={snap.status} data-offline={offline || undefined} aria-label="Live game feedback">
      <span className={`lf-dot ${dotClass}`} title={dotLabel} aria-hidden="true" />
      <span className={`lf-bars${listening && snap.speaking ? ' speaking' : ''}`} aria-hidden="true">
        <i /><i /><i />
      </span>
      <span className={`lf-caption${snap.interim && !offline ? ' interim' : ''}${errored || offline ? ' err' : ''}`} data-testid="live-feedback-caption" title={caption}>
        {caption}
      </span>
      <span className="lf-controls">
        {/* Retry only for a stopped mic; an outage retries on its own, and the player can still pause it. */}
        {errored ? (
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus} onClick={() => ctrlRef.current?.retry()}>
            Retry
          </button>
        ) : (
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus}
            onClick={() => { autoPausedRef.current = false; if (paused) ctrlRef.current?.resume(); else ctrlRef.current?.pause(); }}>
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
