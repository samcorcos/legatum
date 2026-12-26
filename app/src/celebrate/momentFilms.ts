import { currentCampaign } from '../store';
import { filmUrl } from './filmManifest';

export type MomentFilm = 'opening' | 'victory' | 'defeat';

// Scoped per campaign (defaulting to the active campaign id), so reopening a screen in the same
// campaign never replays the vignette and starting a new campaign never inherits the previous one.
const playedByCampaign = new Map<string, Set<MomentFilm>>();
const scopeOf = (campaign?: string) => campaign ?? currentCampaign();

/** Each vignette plays once per campaign. */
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
export const resetMomentFilms = (): void => {
  playedByCampaign.clear();
};
