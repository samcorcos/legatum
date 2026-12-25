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
  /** Accumulated animation ms before `start` (preserved when playback speed changes mid-animation). */
  offset?: number;
  rate?: number;
  /** Held at its first frame (`offset`) until the attackers' sprite sheets decode. */
  hold?: boolean;
  plan?: { total: number } | null;
  moments?: { total: number } | null;
}

/** Playback speed multiplier applied to map animations during Observer mode. */
export function observerAnimRate(speed: ObserverSpeed): number {
  if (speed <= 0.5) return 0.65;
  if (speed >= 8) return 1;
  return speed;
}

/** Current position along an animation timeline in animation ms, continuous across mid-animation rate changes. */
export function observerAnimElapsedMs(
  anim: Pick<ObserverAnimTiming, 'start' | 'offset' | 'rate' | 'hold'>,
  now: number,
): number {
  if (anim.hold) return anim.offset ?? 0;
  const rate = Math.max(0.25, anim.rate ?? 1);
  return (anim.offset ?? 0) + Math.max(0, (now - anim.start) * rate);
}

/**
 * Preserves monotonic battle-cue age when a rate-scaled combat animation snaps off on the same turn
 * (e.g. switching 4× → 8× timelapse while paused or disabling Map animations), so already-faded cues
 * never resurrect against wall-clock `cues.start`.
 */
export function rebaseCueStart(
  cueStart: number,
  prevAnim: Pick<ObserverAnimTiming, 'start' | 'offset' | 'rate'>,
  now: number,
): number {
  return Math.min(cueStart, now - observerAnimElapsedMs(prevAnim, now));
}

export function isMapMotionDisabled(): boolean {
  if (!useCombatFx.getState().enabled) return true;
  return typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

/** Whether `anim` still has fights of yours to play one at a time, its strip up or not: what Esc skips (#2428). */
export function fightsLeft(anim: (Pick<ObserverAnimTiming, 'start' | 'offset' | 'rate' | 'hold'> & { plan?: { queue?: { end: number; skipped?: boolean } } | null }) | null): boolean {
  const q = anim?.plan?.queue;
  return !!q && !q.skipped && !isMapMotionDisabled() && observerAnimElapsedMs(anim!, performance.now()) < q.end;
}

/** Dead smoke-fade tail trimmed during continuous Observer playback so turns flow without pausing. */
const CONTINUOUS_TAIL_TRIM_MS = 400;

/**
 * Delay before advancing to the next turn during Observer playback.
 * Uses the renderer's actual remaining animation timeline (scaled by `anim.rate`, minus elapsed
 * wall time) so multi-phase ranged + movement/melee/death/capture turns play smoothly at 0.5×–4×
 * without teleporting, stalling on completed animations, or ignoring disabled motion.
 */
export function observerStepDelayMs(
  speed: ObserverSpeed,
  anim: ObserverAnimTiming | null | undefined,
  now: number = typeof performance !== 'undefined' ? performance.now() : Date.now(),
  motionDisabled: boolean = isMapMotionDisabled(),
): number {
  const base = OBSERVER_INTERVAL_MS[speed];
  if (!anim || speed >= 8 || motionDisabled) return base;
  const rate = Math.max(0.25, anim.rate ?? 1);
  const planActiveMs = anim.plan ? Math.max(0, anim.plan.total - CONTINUOUS_TAIL_TRIM_MS) : 0;
  const totalAnimMs = Math.max(anim.duration, planActiveMs, anim.moments?.total ?? 0);
  const elapsedAnimMs = observerAnimElapsedMs(anim, now);
  const remainingWallMs = Math.max(0, (totalAnimMs - elapsedAnimMs) / rate);
  if (remainingWallMs <= 0) return base;
  const pad = speed <= 1 ? 80 : 30;
  return Math.max(base, Math.ceil(remainingWallMs + pad));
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
