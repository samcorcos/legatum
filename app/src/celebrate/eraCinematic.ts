// The era cinematics (the immutable R2 manifest): a short film that plays full screen before the era takeover's
// card. Unlike the paintings there is no fallback: an era without its own film goes straight to the card.
import { CITY_ERAS } from '../map/cityArt';
import { filmUrl } from './filmManifest';
import { currentFilmScope } from './filmScope';

/** The film for a 0-based era, or null when that era has none yet. */
export function eraCinematic(era: number): string | null {
  const name = CITY_ERAS[Math.round(era)];
  return name ? filmUrl(name) : null;
}

// A film plays once per era per game (local campaign or online gameId via `currentFilmScope()`): reopening the
// takeover shows its card, not the film, and starting or joining another game never inherits the previous one.
const playedByScope = new Map<string, Set<number>>();
const scopeOf = (scope?: string) => scope ?? currentFilmScope();

export const eraFilmPlayed = (era: number, scope?: string): boolean =>
  playedByScope.get(scopeOf(scope))?.has(Math.round(era)) ?? false;

export const markEraFilmPlayed = (era: number, scope?: string): void => {
  const key = scopeOf(scope);
  let set = playedByScope.get(key);
  if (!set) {
    set = new Set();
    playedByScope.set(key, set);
  }
  set.add(Math.round(era));
};

/** Tests only: forget which films have played. */
export const resetEraFilms = (): void => { playedByScope.clear(); };
