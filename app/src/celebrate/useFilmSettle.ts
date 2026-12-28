import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { FILM_SETTLE_MS } from './momentActions';

export { FILM_SETTLE_MS };

/** Explicit lifecycle for a takeover's introductory film and post-film keyboard settle window. */
export type FilmPhase = 'playing' | 'settling' | 'ready';

export interface UseFilmSettleOptions {
  /** Film URL to play when eligible, or null when suppressed/unavailable. */
  url: string | null;
  /** Whether the host takeover is currently active/visible (default true). */
  active?: boolean;
  /** Identity key for this film showing; changing it re-evaluates eligibility. */
  resetKey: unknown;
  /** Whether this film was already played (evaluated once per active showing). */
  alreadyPlayed?: boolean;
  /** Called once when playback finishes (ended, errored, or skipped). */
  onFinish?: () => void;
  /** Settle duration in ms before Enter/Escape unlock on the revealed card. */
  settleMs?: number;
}

export interface FilmSettleState {
  phase: FilmPhase;
  /** Synchronous phase ref for capture-phase key handlers before React commits. */
  phaseRef: React.RefObject<FilmPhase>;
  /** Film URL latched for the current playing session, or null when not playing. */
  playingUrl: string | null;
  playing: boolean;
  settling: boolean;
  /** Transition playing -> settling -> ready. Idempotent. */
  finish: () => void;
}

interface MachineState {
  active: boolean;
  resetKey: unknown;
  phase: FilmPhase;
  playingUrl: string | null;
}

function initialState(active: boolean, resetKey: unknown, url: string | null, alreadyPlayed: boolean): MachineState {
  if (active && url && !alreadyPlayed) {
    return { active, resetKey, phase: 'playing', playingUrl: url };
  }
  return { active, resetKey, phase: 'ready', playingUrl: null };
}

/**
 * Shared film + settle state machine (`playing -> settling -> ready`).
 *
 * Single source of truth: both the capture-phase Enter/Escape guard (`phaseRef`) and the
 * `data-settling` attribute (`settling`) are driven by the same phase transition and timer,
 * eliminating timestamp-vs-timeout drift.
 */
export function useFilmSettle({
  url,
  active = true,
  resetKey,
  alreadyPlayed = false,
  onFinish,
  settleMs = FILM_SETTLE_MS,
}: UseFilmSettleOptions): FilmSettleState {
  const [state, setState] = useState<MachineState>(() => initialState(active, resetKey, url, alreadyPlayed));

  let current = state;
  if (state.active !== active || !Object.is(state.resetKey, resetKey)) {
    current = initialState(active, resetKey, url, alreadyPlayed);
    setState(current);
  } else if (state.phase === 'playing' && !url) {
    current = { ...state, phase: 'ready', playingUrl: null };
    setState(current);
  }

  const phaseRef = useRef<FilmPhase>(current.phase);
  const onFinishRef = useRef(onFinish);
  onFinishRef.current = onFinish;

  useLayoutEffect(() => {
    phaseRef.current = current.phase;
  }, [current.phase]);

  const finish = useCallback(() => {
    if (phaseRef.current !== 'playing') return;
    phaseRef.current = 'settling';
    onFinishRef.current?.();
    setState((prev) => (prev.phase === 'playing' ? { ...prev, phase: 'settling', playingUrl: null } : prev));
  }, []);

  useEffect(() => {
    if (!active || current.phase !== 'settling') return;
    const timer = setTimeout(() => {
      phaseRef.current = 'ready';
      setState((prev) => (prev.phase === 'settling' ? { ...prev, phase: 'ready', playingUrl: null } : prev));
    }, settleMs);
    return () => clearTimeout(timer);
  }, [active, current.phase, settleMs]);

  useEffect(() => {
    if (!active) return;
    const swallow = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      if (phaseRef.current === 'settling' && (e.key === 'Enter' || e.key === 'Escape')) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    };
    window.addEventListener('keydown', swallow, true);
    return () => window.removeEventListener('keydown', swallow, true);
  }, [active]);

  return {
    phase: current.phase,
    phaseRef,
    playingUrl: current.phase === 'playing' ? current.playingUrl : null,
    playing: current.phase === 'playing',
    settling: current.phase === 'settling',
    finish,
  };
}
