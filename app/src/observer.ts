import type { GameClient } from './client';
import { useCombatFx } from './feel';
import type { PlayerId, PlayerView, TurnResult } from './types';

/** Omniscient God view ('god') or a specific AI empire's fogged seat (PlayerId). */
export type ObserverPerspective = 'god' | PlayerId;

export type ObserverSpeed = 0.5 | 1 | 2 | 4 | 8;

export const OBSERVER_SPEEDS: readonly ObserverSpeed[] = [0.5, 1, 2, 4, 8];

/** Delay in ms between automatic turns while Observer playback is running. */
export const OBSERVER_INTERVAL_MS: Record<ObserverSpeed, number> = {
  0.5: 1800,
  1: 900,
  2: 400,
  4: 120,
  8: 16,
};

export interface ObserverSnapshot {
  turn: number;
  /** Exact serialized engine state from `client.save()`. */
  save: string;
  hash: string;
  /** Turn result that produced this snapshot (absent for the initial turn). */
  turnResult?: TurnResult;
}

export interface ObserverState {
  active: boolean;
  playing: boolean;
  speed: ObserverSpeed;
  perspective: ObserverPerspective;
  /** Hide non-essential HUD panels for clean full-map timelapse watching/recording. */
  cleanHud?: boolean;
  /** Monotonic counter bumped when the user requests framing the entire map. */
  fitWorldSeq?: number;
  /** Deterministic snapshots indexed from the initial turn (0 = start). */
  history: ObserverSnapshot[];
  /** Current position in `history`. */
  cursor: number;
}

export const INACTIVE_OBSERVER: ObserverState = {
  active: false,
  playing: false,
  speed: 1,
  perspective: 'god',
  cleanHud: false,
  fitWorldSeq: 0,
  history: [],
  cursor: 0,
};

export function createObserverState(turn: number, save: string, hash: string): ObserverState {
  return {
    active: true,
    playing: false,
    speed: 1,
    perspective: 'god',
    cleanHud: false,
    fitWorldSeq: 0,
    history: [{ turn, save, hash }],
    cursor: 0,
  };
}

/** At 8× timelapse speed, skip unit/combat glide animations and audio chatter so turns snap cleanly. */
export function isTimelapseSpeed(obs: ObserverState): boolean {
  return obs.active && obs.speed >= 8;
}

export interface ObserverAnimTiming {
  start: number;
  duration: number;
  plan?: { total: number } | null;
  moments?: { total: number } | null;
}

export function isMapMotionDisabled(): boolean {
  if (!useCombatFx.getState().enabled) return true;
  return typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Delay before advancing to the next turn during Observer playback.
 * Uses the renderer's actual remaining animation timeline (`plan.total`, `moments.total`,
 * `duration`, minus elapsed `now - anim.start`) so multi-phase ranged + movement/melee/death/capture
 * turns play through cleanly at normal viewing speeds without stalling on already-finished
 * animations or when Map animations / reduced motion are disabled.
 */
export function observerStepDelayMs(
  speed: ObserverSpeed,
  anim: ObserverAnimTiming | null | undefined,
  now: number = typeof performance !== 'undefined' ? performance.now() : Date.now(),
  motionDisabled: boolean = isMapMotionDisabled(),
): number {
  const base = OBSERVER_INTERVAL_MS[speed];
  if (!anim || speed >= 8 || motionDisabled) return base;
  const totalMs = Math.max(anim.duration, anim.plan?.total ?? 0, anim.moments?.total ?? 0);
  const elapsed = Math.max(0, now - anim.start);
  const remaining = Math.max(0, totalMs - elapsed);
  if (remaining <= 0) return base;
  if (speed <= 1) return Math.max(base, remaining + 120);
  if (speed === 2) return Math.max(base, remaining + 60);
  return Math.max(base, Math.min(remaining, 600));
}

/** Read the active perspective's view from the engine without mutating state. */
export function readObserverView(client: GameClient, perspective: ObserverPerspective): PlayerView {
  if (perspective === 'god') {
    return typeof client.observerView === 'function' ? client.observerView() : client.view(0);
  }
  return client.view(perspective);
}

/** Events visible to the active observer perspective for a resolved turn (never falls back to omniscient events for a faction). */
export function observerEventsFor(result: TurnResult, perspective: ObserverPerspective): TurnResult['events'] {
  if (perspective === 'god') return result.events;
  return result.events_by_player?.[perspective] ?? [];
}

export function canStepBack(obs: ObserverState): boolean {
  return obs.active && obs.cursor > 0;
}
