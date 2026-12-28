// The first barbarian raid on one of your cities (a loot or a burn) plays a short film once per game, then the city's
// own card says what was lost. "Seen" is kept per game scope (local campaign or online `gameId` via `filmScope.ts`) and
// seat in browser storage, so a reload, a reopened report or a later raid never plays it again; a new local game or
// online game starts a fresh record. Shared by the desktop film (`RaidFilm.tsx`) and the phone's
// (`mobile/moments/PhoneMoment.tsx`). No JSX.
import { useCallback, useEffect, useRef, useState } from 'react';
import { observerAnimElapsedMs } from '../observer';
import { useGame, type State } from '../store';
import { filmUrl } from './filmManifest';

export const RAID_FILM = 'barbarian-raid';
export type RaidFilmPhase = 'waiting-combat' | 'playing' | 'done';
const key = (campaign: string, seat: number) => `legatum.raidFilm.${campaign}.${seat}`;
const storage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };

/** Whether this game's seat has yet to see the raid film (and there is a film to see). */
export function raidFilmWanted(campaign: string, seat: number): boolean {
  if (!filmUrl(RAID_FILM)) return false;
  try { return storage()?.getItem(key(campaign, seat)) !== '1'; } catch { return true; }
}

export function markRaidFilmSeen(campaign: string, seat: number): void {
  try { storage()?.setItem(key(campaign, seat), '1'); } catch { /* storage blocked: it may play again next raid */ }
}

/**
 * How long the film waits for the turn's combat playback on the map (the loot itself) to finish: 0 to play now,
 * Infinity while the playback is held. Measured on the playback clock, so a playback held for its sprite sheets (or
 * sped up) is waited for exactly.
 */
export function raidFilmWaitMs(anim: State['anim'], now: number): number {
  if (!anim?.plan) return 0;
  if (anim.hold) return Infinity;
  const left = Math.max(anim.duration, anim.plan.total) - observerAnimElapsedMs(anim, now);
  return left / Math.max(0.25, anim.rate ?? 1);
}

/** Shared wait/finish state machine for desktop `RaidFilm` and phone `RaidPlate`. */
export function useRaidFilm(dismiss: () => void, onFilmDone?: () => void): {
  src: string | null;
  phase: RaidFilmPhase;
  finish: () => void;
} {
  const src = filmUrl(RAID_FILM);
  const anim = useGame((s) => s.anim);
  const [phase, setPhase] = useState<RaidFilmPhase>(() => {
    if (!src) return 'done';
    return raidFilmWaitMs(anim, performance.now()) <= 0 ? 'playing' : 'waiting-combat';
  });
  const callbacks = useRef({ dismiss, onFilmDone });
  callbacks.current = { dismiss, onFilmDone };
  const dismissed = useRef(false);

  // Missing film asset must advance the queue immediately instead of stalling on a held moment.
  useEffect(() => {
    if (src || dismissed.current) return;
    dismissed.current = true;
    setPhase('done');
    callbacks.current.dismiss();
  }, [src]);

  useEffect(() => {
    if (!src || phase !== 'waiting-combat') return;
    const wait = raidFilmWaitMs(anim, performance.now());
    if (wait === Infinity) return;
    if (wait <= 0) { setPhase('playing'); return; }
    const timer = setTimeout(() => setPhase('playing'), wait);
    return () => clearTimeout(timer);
  }, [anim, phase, src]);

  const finish = useCallback(() => {
    if (dismissed.current) return;
    dismissed.current = true;
    setPhase('done');
    callbacks.current.onFilmDone?.();
    callbacks.current.dismiss();
  }, []);

  return { src, phase, finish };
}
