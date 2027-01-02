// Opt-in Live Game Feedback (#1888): continuous voice narration during play using the browser's
// Web Speech API (SpeechRecognition / webkitSpeechRecognition). Only finalized text transcripts
// (stamped with turn, ISO timestamp, and optional UI focus) are kept and uploaded with the game
// archive; raw audio is never captured or uploaded by Legatum.
import { accountsEnabled, getAccountSnapshot } from './platform/accounts';
import { inDesktopApp } from './platform/app';

export const MAX_LIVE_FEEDBACK = 2000;
export const FEEDBACK_TEXT_MAX = 1000;
export const FEEDBACK_FOCUS_MAX = 64;

export interface LiveFeedbackFocus {
  hex?: [number, number];
  selection?: string;
  panel?: string;
}

export interface LiveFeedbackEntry {
  turn: number;
  ts: string;
  text: string;
  focus?: LiveFeedbackFocus;
}

export type LiveFeedbackStatus =
  | 'off'
  | 'starting'
  | 'listening'
  | 'restarting'
  | 'paused'
  | 'error';

export interface LiveFeedbackSnapshot {
  status: LiveFeedbackStatus;
  speaking: boolean;
  interim: string;
  error: string | null;
  /** When the speech service went offline (ms since epoch); null while it works. Retries continue meanwhile. */
  offlineSince: number | null;
  /** Length of the last offline spell longer than a minute, until the next captured line (ms). */
  lastGapMs: number | null;
}

export const INITIAL_LIVE_FEEDBACK_SNAPSHOT: LiveFeedbackSnapshot = {
  status: 'off',
  speaking: false,
  interim: '',
  error: null,
  offlineSince: null,
  lastGapMs: null,
};

/** Minimal structural subset of the browser's Web Speech API SpeechRecognition instance. */
export interface SpeechRecognitionLike {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  processLocally?: boolean;
  onstart: (() => void) | null;
  onend: (() => void) | null;
  onerror: ((ev: { error?: string }) => void) | null;
  onspeechstart: (() => void) | null;
  onspeechend: (() => void) | null;
  onresult: ((ev: {
    resultIndex: number;
    results: ArrayLike<{ isFinal: boolean; 0?: { transcript?: string } }>;
  }) => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}

export type SpeechRecognitionCtor = (new () => SpeechRecognitionLike) & {
  available?: (opts: { langs: string[]; processLocally: boolean }) => Promise<string>;
};

export function getSpeechRecognitionCtor(win: unknown = typeof window !== 'undefined' ? window : undefined): SpeechRecognitionCtor | null {
  if (!win || typeof win !== 'object') return null;
  const w = win as { SpeechRecognition?: SpeechRecognitionCtor; webkitSpeechRecognition?: SpeechRecognitionCtor };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}

/** Live voice feedback needs a browser speech service. The desktop app's Electron has the API but no service behind
 * it (every attempt fails), so the option is not offered there. */
export function speechRecognitionSupported(): boolean {
  return !inDesktopApp() && getSpeechRecognitionCtor() !== null;
}

/** An unanswered check can preserve an opt-in, but only a confirmed grant may start the mic. */
export function liveFeedbackAccess(account = getAccountSnapshot()): boolean | undefined {
  if (!account.session || !accountsEnabled() || !speechRecognitionSupported()) return false;
  return account.liveFeedbackAllowed;
}

export function clipFeedbackFocus(focus?: LiveFeedbackFocus): LiveFeedbackFocus | undefined {
  if (!focus) return undefined;
  const out: LiveFeedbackFocus = {};
  if (focus.hex && Number.isInteger(focus.hex[0]) && Number.isInteger(focus.hex[1])) {
    out.hex = [focus.hex[0], focus.hex[1]];
  }
  if (focus.selection) {
    const s = focus.selection.trim().slice(0, FEEDBACK_FOCUS_MAX);
    if (s) out.selection = s;
  }
  if (focus.panel) {
    const p = focus.panel.trim().slice(0, FEEDBACK_FOCUS_MAX);
    if (p) out.panel = p;
  }
  return Object.keys(out).length ? out : undefined;
}

export function makeFeedbackEntry(turn: number, text: string, focus?: LiveFeedbackFocus, now: Date = new Date()): LiveFeedbackEntry | null {
  const cleaned = text.replace(/\s+/g, ' ').trim().slice(0, FEEDBACK_TEXT_MAX);
  if (!cleaned) return null;
  const clippedFocus = clipFeedbackFocus(focus);
  return {
    turn: Math.max(0, Math.min(10_000, Math.trunc(turn))),
    ts: now.toISOString(),
    text: cleaned,
    ...(clippedFocus ? { focus: clippedFocus } : {}),
  };
}

/** Validate and normalize restored feedback entries so malformed save data cannot cause a 422 on upload. */
export function sanitizeLiveFeedback(raw: unknown): LiveFeedbackEntry[] {
  if (!Array.isArray(raw)) return [];
  const out: LiveFeedbackEntry[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const rec = item as Record<string, unknown>;
    if (typeof rec.turn !== 'number' || !Number.isFinite(rec.turn)) continue;
    if (typeof rec.text !== 'string') continue;
    const parsedDate = typeof rec.ts === 'string' && !Number.isNaN(Date.parse(rec.ts))
      ? new Date(rec.ts)
      : new Date();
    let focus: LiveFeedbackFocus | undefined;
    if (rec.focus && typeof rec.focus === 'object') {
      const f = rec.focus as Record<string, unknown>;
      focus = {};
      if (Array.isArray(f.hex) && f.hex.length === 2 && Number.isInteger(f.hex[0]) && Number.isInteger(f.hex[1])) {
        focus.hex = [f.hex[0] as number, f.hex[1] as number];
      }
      if (typeof f.selection === 'string') focus.selection = f.selection;
      if (typeof f.panel === 'string') focus.panel = f.panel;
    }
    const entry = makeFeedbackEntry(rec.turn, rec.text, focus, parsedDate);
    if (entry) out.push(entry);
  }
  return out.slice(-MAX_LIVE_FEEDBACK);
}

function errorLabel(code: string | undefined): { message: string; fatal: boolean } {
  switch (code) {
    case 'not-allowed':
    case 'service-not-allowed':
      return { message: 'Mic blocked — allow in browser', fatal: true };
    case 'audio-capture':
      return { message: 'No microphone', fatal: true };
    // A network blip is not the player's to fix: it is retried with backoff (see NETWORK_BACKOFF_MS).
    case 'language-not-supported':
      return { message: 'Language unsupported', fatal: true };
    default:
      return { message: 'Speech stopped', fatal: false };
  }
}

export interface LiveFeedbackController {
  start(): void;
  pause(): void;
  resume(): void;
  retry(): void;
  stop(): void;
}

export interface LiveFeedbackControllerOptions {
  ctor?: SpeechRecognitionCtor | null;
  /** Recheck even for automatic retries and when a hidden tab becomes visible. */
  canStart?: () => boolean;
  onState(snap: LiveFeedbackSnapshot): void;
  onFinalText(text: string): void;
  setTimer?: (fn: () => void, ms: number) => ReturnType<typeof setTimeout> | number;
  clearTimer?: (id: ReturnType<typeof setTimeout> | number) => void;
  now?: () => number;
}

const MAX_CONSECUTIVE_RESTART_ERRORS = 3;
const SPEECH_LANG = 'en-US';
/** Waits between retries after the speech service drops (Chrome's runs on Google's servers); the last repeats forever. */
export const NETWORK_BACKOFF_MS = [1000, 2000, 5000, 10_000, 30_000] as const;
/** A recognizer that stays up this long after starting has reached the service again. */
const ONLINE_CONFIRM_MS = 5000;
/** Offline spells shorter than this are not reported once recovered. */
const REPORT_GAP_MS = 60_000;

/**
 * Truthful Web Speech controller: the `listening` state (red dot) is driven strictly by
 * the recognizer's own `onstart` / `onend` / `onerror` events, never by the user toggle.
 */
export function createLiveFeedbackController(opts: LiveFeedbackControllerOptions): LiveFeedbackController {
  const ctor = opts.ctor !== undefined ? opts.ctor : getSpeechRecognitionCtor();
  const setTimer: (fn: () => void, ms: number) => ReturnType<typeof setTimeout> | number =
    opts.setTimer ?? ((fn, ms) => globalThis.setTimeout(fn, ms));
  const clearTimer: (id: ReturnType<typeof setTimeout> | number) => void =
    opts.clearTimer ?? ((id) => globalThis.clearTimeout(id as ReturnType<typeof setTimeout>));

  let rec: SpeechRecognitionLike | null = null;
  let wanted = false;
  let paused = false;
  let fatalError: string | null = null;
  let consecutiveErrors = 0;
  let restartTimer: ReturnType<typeof setTimeout> | number | null = null;
  let onlineTimer: ReturnType<typeof setTimeout> | number | null = null;
  let networkFailures = 0;
  const now = opts.now ?? (() => Date.now());
  let snap: LiveFeedbackSnapshot = { ...INITIAL_LIVE_FEEDBACK_SNAPSHOT };
  let localPackAvailability: 'unknown' | 'available' | 'unavailable' = 'unknown';

  // Pre-warm on-device pack check in the background so start()/resume()/retry() never await
  // before inst.start() and preserve the browser's user-gesture requirement for mic prompts.
  if (ctor && typeof ctor.available === 'function') {
    Promise.resolve(ctor.available({ langs: [SPEECH_LANG], processLocally: true }))
      .then((res) => {
        localPackAvailability = res === 'available' ? 'available' : 'unavailable';
      })
      .catch(() => {
        localPackAvailability = 'unavailable';
      });
  }

  const emit = (next: Partial<LiveFeedbackSnapshot>) => {
    snap = { ...snap, ...next };
    opts.onState(snap);
  };

  const cancelRestart = () => {
    if (restartTimer !== null) {
      clearTimer(restartTimer);
      restartTimer = null;
    }
    if (onlineTimer !== null) {
      clearTimer(onlineTimer);
      onlineTimer = null;
    }
  };

  /** The service answered again: clear the outage and, if it was long, report its length. */
  const markOnline = () => {
    networkFailures = 0;
    if (snap.offlineSince === null) return;
    const gap = now() - snap.offlineSince;
    emit({ offlineSince: null, error: null, lastGapMs: gap >= REPORT_GAP_MS ? gap : snap.lastGapMs });
  };

  const detach = () => {
    if (!rec) return;
    const old = rec;
    rec = null;
    old.onstart = null;
    old.onend = null;
    old.onerror = null;
    old.onspeechstart = null;
    old.onspeechend = null;
    old.onresult = null;
    try { old.abort(); } catch { /* ignore */ }
  };

  const startInstance = (speechCtor: SpeechRecognitionCtor) => {
    if (!wanted || paused || fatalError) return;
    const inst = new speechCtor();
    inst.continuous = true;
    inst.interimResults = true;
    inst.lang = SPEECH_LANG;
    // Only enable on-device recognition when SpeechRecognition.available() confirmed the local pack
    // is installed; setting processLocally unconditionally fails with language-not-supported on Chrome.
    if (localPackAvailability === 'available') {
      try { inst.processLocally = true; } catch { /* fall back to browser default */ }
    }
    rec = inst;

    inst.onstart = () => {
      if (rec !== inst) return;
      fatalError = null;
      emit({ status: 'listening', ...(snap.offlineSince === null ? { error: null } : {}) });
      // Chrome can start and then fail at once with a network error: count it as back only once it holds.
      if (snap.offlineSince !== null) {
        if (onlineTimer !== null) clearTimer(onlineTimer);
        onlineTimer = setTimer(() => {
          onlineTimer = null;
          if (rec === inst) markOnline();
        }, ONLINE_CONFIRM_MS);
      }
    };

    inst.onspeechstart = () => {
      if (rec !== inst) return;
      emit({ speaking: true });
    };

    inst.onspeechend = () => {
      if (rec !== inst) return;
      emit({ speaking: false });
    };

    inst.onresult = (ev) => {
      if (rec !== inst) return;
      consecutiveErrors = 0;
      markOnline();
      let interim = '';
      for (let i = ev.resultIndex; i < ev.results.length; i++) {
        const res = ev.results[i];
        const transcript = res?.[0]?.transcript ?? '';
        if (res.isFinal) {
          const trimmed = transcript.replace(/\s+/g, ' ').trim();
          if (trimmed) {
            opts.onFinalText(trimmed);
            if (snap.lastGapMs !== null) emit({ lastGapMs: null });
          }
        } else {
          interim += transcript;
        }
      }
      emit({ interim: interim.trim() });
    };

    inst.onerror = (ev) => {
      if (rec !== inst) return;
      const code = ev?.error;
      // Normal silence timeout or intentional pause/stop: let onend handle restart or stay paused.
      if (code === 'no-speech' || code === 'aborted') {
        emit({ speaking: false, interim: '' });
        return;
      }
      if (code === 'network') {
        // Keep trying for as long as the player has it on; the pill says since when.
        cancelRestart();
        detach();
        const delay = NETWORK_BACKOFF_MS[Math.min(networkFailures, NETWORK_BACKOFF_MS.length - 1)];
        networkFailures += 1;
        emit({
          status: 'restarting', speaking: false, interim: '', error: 'Speech service offline',
          offlineSince: snap.offlineSince ?? now(),
        });
        restartTimer = setTimer(() => {
          restartTimer = null;
          if (wanted && !paused && !fatalError) launch();
        }, delay);
        return;
      }
      const info = errorLabel(code);
      if (info.fatal) {
        fatalError = info.message;
        cancelRestart();
        detach();
        emit({ status: 'error', speaking: false, interim: '', error: info.message, offlineSince: null });
      } else {
        consecutiveErrors += 1;
        if (consecutiveErrors >= MAX_CONSECUTIVE_RESTART_ERRORS) {
          fatalError = info.message;
          cancelRestart();
          detach();
          emit({ status: 'error', speaking: false, interim: '', error: info.message, offlineSince: null });
        } else {
          emit({ speaking: false, interim: '' });
        }
      }
    };

    inst.onend = () => {
      if (rec !== inst) return;
      rec = null;
      cancelRestart();
      if (!wanted) {
        emit({ status: 'off', speaking: false, interim: '', error: null, offlineSince: null });
        return;
      }
      if (paused) {
        emit({ status: 'paused', speaking: false, interim: '', error: null, offlineSince: null });
        return;
      }
      if (fatalError) {
        emit({ status: 'error', speaking: false, interim: '', error: fatalError, offlineSince: null });
        return;
      }
      // Chrome ends continuous recognition after ~60s of silence: drop the red dot immediately
      // while restarting so the indicator never lies.
      emit({ status: 'restarting', speaking: false, interim: '' });
      const delay = consecutiveErrors > 0 ? 1000 : 250;
      restartTimer = setTimer(() => {
        restartTimer = null;
        if (wanted && !paused && !fatalError) launch();
      }, delay);
    };

    try {
      emit({
        status: snap.status === 'restarting' ? 'restarting' : 'starting',
        speaking: false,
        interim: '',
        ...(snap.offlineSince === null ? { error: null } : {}),
      });
      inst.start();
    } catch {
      consecutiveErrors += 1;
      detach();
      if (consecutiveErrors >= MAX_CONSECUTIVE_RESTART_ERRORS) {
        fatalError = 'Could not start mic';
        emit({ status: 'error', speaking: false, interim: '', error: fatalError, offlineSince: null });
      } else {
        emit({ status: 'restarting', speaking: false, interim: '' });
        restartTimer = setTimer(() => {
          restartTimer = null;
          if (wanted && !paused && !fatalError) launch();
        }, 500);
      }
    }
  };

  const launch = () => {
    cancelRestart();
    detach();
    if (!wanted || paused || (opts.canStart && !opts.canStart())) return;
    if (!ctor) {
      fatalError = 'Browser unsupported';
      emit({ status: 'error', speaking: false, interim: '', error: fatalError, offlineSince: null });
      return;
    }
    startInstance(ctor);
  };

  return {
    start() {
      wanted = true;
      paused = false;
      fatalError = null;
      consecutiveErrors = 0;
      networkFailures = 0;
      launch();
    },
    pause() {
      if (!wanted || fatalError) return;
      paused = true;
      cancelRestart();
      detach();
      // A paused mic loses nothing, so an outage stops counting here.
      networkFailures = 0;
      emit({ status: 'paused', speaking: false, interim: '', error: null, offlineSince: null });
    },
    resume() {
      if (!wanted) return;
      paused = false;
      fatalError = null;
      consecutiveErrors = 0;
      networkFailures = 0;
      launch();
    },
    retry() {
      if (!wanted) wanted = true;
      paused = false;
      fatalError = null;
      consecutiveErrors = 0;
      networkFailures = 0;
      launch();
    },
    stop() {
      wanted = false;
      paused = false;
      fatalError = null;
      consecutiveErrors = 0;
      networkFailures = 0;
      cancelRestart();
      detach();
      emit({ ...INITIAL_LIVE_FEEDBACK_SNAPSHOT });
    },
  };
}
