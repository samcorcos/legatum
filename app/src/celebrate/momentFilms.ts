import { filmUrl } from './filmManifest';
import { currentFilmScope } from './filmScope';

export type MomentFilm = 'opening' | 'victory' | 'defeat';

// Scoped per game (local campaign or online gameId via `currentFilmScope()`), so reopening a screen in the
// same game never replays the vignette and starting/joining another game never inherits the previous one.
const playedByScope = new Map<string, Set<MomentFilm>>();
const scopeOf = (scope?: string) => scope ?? currentFilmScope();

/** Each vignette plays once per game (local campaign or online game). */
export const momentFilm = (kind: MomentFilm, scope?: string): string | null =>
  playedByScope.get(scopeOf(scope))?.has(kind) ? null : filmUrl(kind);

export const finishMomentFilm = (kind: MomentFilm, scope?: string): void => {
  const key = scopeOf(scope);
  let set = playedByScope.get(key);
  if (!set) {
    set = new Set();
    playedByScope.set(key, set);
  }
  set.add(kind);
};

/** Tests only. */
export const resetMomentFilms = (): void => {
  playedByScope.clear();
};
