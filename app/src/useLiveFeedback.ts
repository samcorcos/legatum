import { useEmpirePanel } from './map/empirePanelShown';
import { useCallback, useEffect, useRef, useState } from 'react';
import {
  INITIAL_LIVE_FEEDBACK_SNAPSHOT,
  createLiveFeedbackController,
  liveFeedbackAccess,
  makeFeedbackEntry,
  type LiveFeedbackController,
  type LiveFeedbackEntry,
  type LiveFeedbackFocus,
  type LiveFeedbackSnapshot,
} from './liveFeedback';
import { refreshAccount, useAccount } from './platform/accounts';
import { useGame } from './store';
import { feel } from './feel';

/** A dropped speech service is heard once it has lasted this long (shorter blips recover unheard)... */
export const OFFLINE_ALERT_AFTER_MS = 10_000;
/** ...and again this often while it stays down, since the player is looking at the map, not the pill. */
export const OFFLINE_ALERT_REPEAT_MS = 5 * 60_000;

export const LIVE_FEEDBACK_CONSENT_TEXT =
  'Your browser’s speech service turns your voice into text (in Chrome, audio goes to Google). Legatum uploads only the text. Nearby voices can be picked up.';

/** "14:32" in the player's own clock. */
const clockTime = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });

/** "8 min", or "1 h 5 min" for a long gap. */
export function gapWords(ms: number): string {
  const min = Math.max(1, Math.round(ms / 60_000));
  return min < 60 ? `${min} min` : `${Math.floor(min / 60)} h${min % 60 ? ` ${min % 60} min` : ''}`;
}

export function currentFocus(): LiveFeedbackFocus | undefined {
  const s = useGame.getState();
  const v = s.views?.[s.seat];
  const focus: LiveFeedbackFocus = {};
  if (s.techOpen) focus.panel = 'tech';
  else if (s.reportOpen) focus.panel = 'report';
  else if (s.citiesOpen) focus.panel = 'cities';
  else if (s.diplomacyOpen) focus.panel = s.diplomacyTeam !== null ? `diplomacy:${s.diplomacyTeam}` : 'diplomacy';
  else if (useEmpirePanel.getState().shown && !s.selection) { const { section } = useEmpirePanel.getState(); focus.panel = section === 'Diplomacy' && s.diplomacyTeam !== null ? `diplomacy:${s.diplomacyTeam}` : section.toLowerCase(); }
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

export function liveFeedbackView(snap: LiveFeedbackSnapshot, last: LiveFeedbackEntry | null) {
  const listening = snap.status === 'listening';
  const paused = snap.status === 'paused';
  const errored = snap.status === 'error';
  const offline = snap.offlineSince !== null && !paused && !errored;
  const dotClass: 'live' | 'err' | 'paused' = listening && !offline ? 'live' : errored || offline ? 'err' : 'paused';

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

  const dotLabel = offline
    ? 'Not recording: speech service offline'
    : listening
      ? 'Recording live feedback'
      : errored
        ? 'Mic stopped'
        : paused
          ? 'Live feedback paused'
          : 'Connecting microphone';

  return { listening, paused, errored, offline, dotClass, caption, dotLabel };
}

/**
 * Controller lifecycle for `LiveFeedbackPill`.
 * Starts synchronously inside `startWithGesture()` so browsers preserve the
 * user-gesture requirement for microphone prompts (#1920).
 */
export function useLiveFeedback() {
  const account = useAccount();
  const client = useGame((s) => s.client);
  useEffect(() => { if (client) void refreshAccount(); }, [client]);
  const enabled = useGame((s) => s.liveFeedbackEnabled) && liveFeedbackAccess(account) === true;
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

  const createController = useCallback(
    () =>
      createLiveFeedbackController({
        canStart: () => liveFeedbackAccess() === true,
        onState: setSnap,
        onFinalText: (text) => {
          const s = useGame.getState();
          const turn = s.views?.[s.seat]?.turn ?? 0;
          const entry = makeFeedbackEntry(turn, text, currentFocus());
          if (entry) addEntry(entry);
        },
      }),
    [addEntry],
  );

  useEffect(() => {
    if (!enabled || !consented) {
      autoPausedRef.current = false;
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
      autoPausedRef.current = false;
      ctrl.stop();
      if (ctrlRef.current === ctrl) ctrlRef.current = null;
    };
  }, [enabled, consented, createController]);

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

  const startWithGesture = useCallback(() => {
    if (!enabled || liveFeedbackAccess() !== true) return;
    autoPausedRef.current = false;
    if (!ctrlRef.current) {
      const ctrl = createController();
      ctrlRef.current = ctrl;
      ctrl.start();
    }
    setConsented(true);
  }, [enabled, createController, setConsented]);

  const togglePause = useCallback(() => {
    autoPausedRef.current = false;
    if (statusRef.current === 'paused') ctrlRef.current?.resume();
    else ctrlRef.current?.pause();
  }, []);

  const retry = useCallback(() => {
    autoPausedRef.current = false;
    ctrlRef.current?.retry();
  }, []);

  const last = entries.length ? entries[entries.length - 1] : null;
  const view = liveFeedbackView(snap, last);

  return { enabled, consented, entries, last, snap, view, setEnabled, startWithGesture, togglePause, retry, deleteLast };
}
