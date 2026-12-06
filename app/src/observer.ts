import type { GameClient } from './client';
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
  duration: number;
  plan?: {
    volley: number;
    moves: Map<number, { t1: number }[]>;
    clashes: { t: number }[];
    total: number;
  } | null;
}

/**
 * Delay before advancing to the next turn during Observer playback.
 * When a turn has both ranged and melee/movement phases, wait for both phases to finish
 * at normal viewing speeds instead of cutting off movement right after the ranged volley.
 */
export function observerStepDelayMs(speed: ObserverSpeed, anim: ObserverAnimTiming | null | undefined): number {
  const base = OBSERVER_INTERVAL_MS[speed];
  if (!anim || speed >= 8) return base;
  let actionEnd = anim.duration;
  if (anim.plan) {
    actionEnd = Math.max(actionEnd, anim.plan.volley);
    for (const steps of anim.plan.moves.values()) {
      for (const s of steps) actionEnd = Math.max(actionEnd, s.t1);
    }
    for (const c of anim.plan.clashes) {
      actionEnd = Math.max(actionEnd, c.t + 450);
    }
  }
  if (actionEnd <= 0) return base;
  if (speed <= 1) return Math.max(base, actionEnd + 180);
  if (speed === 2) return Math.max(base, actionEnd + 80);
  return Math.max(base, Math.min(actionEnd, 600));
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
