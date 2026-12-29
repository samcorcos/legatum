import { useSyncExternalStore } from 'react';
import { useCombatFx } from '../feel';
import { inPackagedApp } from '../platform/app';
import { introEnabled, useGame } from '../store';
import { useReducedMotion } from '../ui/useReducedMotion';
import { filmUrl } from './filmManifest';
import { useFilmScope } from './filmScope';
import { momentFilm, onMomentFilmFinished } from './momentFilms';

/**
 * True while the opening film (`PeopleIntro.tsx`) covers a new game. The map and the art warm-up wait for it: the film
 * streams at about 9 Mbps, and hundreds of pictures or the 3D map's files fetched beside it made it stop and jump.
 */
export function useOpeningFilmUp(): boolean {
  const begun = useGame((s) => !s.observer.active && s.introSeats.includes(s.seat) && s.views?.[s.seat]?.turn === 1);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const scope = useFilmScope();
  const unplayed = useSyncExternalStore(onMomentFilmFinished, () => momentFilm('opening', scope) !== null);
  return begun && !motionOff && animationsOn && unplayed;
}

/** The film being fetched, held so the browser keeps loading it and hands the same bytes to the player. */
let film: HTMLVideoElement | null = null;
onMomentFilmFinished(() => {
  film?.removeAttribute('src');
  film?.load();
  film = null;
});

/** From the setup screen: fetch the opening film, so Start game plays it from memory. */
export function warmOpeningFilm(): void {
  if (film || typeof document === 'undefined' || inPackagedApp() || !introEnabled() || !useCombatFx.getState().enabled) return;
  if ((navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const url = filmUrl('opening');
  if (!url) return;
  film = document.createElement('video');
  film.muted = true;
  film.preload = 'auto';
  film.src = url;
}

/**
 * Resolves `true` once any warming opening film has buffered enough to play smoothly (or no film is warming),
 * or `false` on abort / timeout so speculative background work like 3D shader warm-up never steals bandwidth
 * from a slow film stream (#3502, #4086).
 */
export function openingFilmReady(signal?: AbortSignal, maxWaitMs = 4000): Promise<boolean> {
  if (signal?.aborted) return Promise.resolve(false);
  if (!film || film.readyState >= 4 || film.error) return Promise.resolve(true);
  const target = film;
  return new Promise((resolve) => {
    let settled = false;
    const finish = (ready: boolean) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      target.removeEventListener('canplaythrough', onReady);
      target.removeEventListener('error', onReady);
      signal?.removeEventListener('abort', onSkip);
      offFinish();
      resolve(ready);
    };
    const onReady = () => finish(true);
    const onSkip = () => finish(false);
    const offFinish = onMomentFilmFinished(onReady);
    const timer = setTimeout(onSkip, maxWaitMs);
    target.addEventListener('canplaythrough', onReady, { once: true });
    target.addEventListener('error', onReady, { once: true });
    signal?.addEventListener('abort', onSkip, { once: true });
  });
}
