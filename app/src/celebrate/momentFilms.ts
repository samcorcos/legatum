import { currentCampaign } from '../store';
import { filmUrl } from './filmManifest';

export type MomentFilm = 'opening' | 'victory' | 'defeat';

// Scoped per campaign so a new game never inherits the previous campaign's played vignettes.
const playedByCampaign = new Map<string, Set<MomentFilm>>();
const scopeOf = (campaign?: string) => campaign ?? currentCampaign();

/** Each vignette plays once per campaign; reopening a card never replays it. */
export const momentFilm = (kind: MomentFilm, campaign?: string): string | null =>
  playedByCampaign.get(scopeOf(campaign))?.has(kind) ? null : filmUrl(kind);

export const finishMomentFilm = (kind: MomentFilm, campaign?: string): void => {
  const scope = scopeOf(campaign);
  let set = playedByCampaign.get(scope);
  if (!set) {
    set = new Set();
    playedByCampaign.set(scope, set);
  }
  set.add(kind);
};

/** Tests only. */
export const resetMomentFilms = (): void => { playedByCampaign.clear(); };
