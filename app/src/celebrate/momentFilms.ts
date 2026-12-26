import { filmUrl } from './filmManifest';

export type MomentFilm = 'opening' | 'victory' | 'defeat';

// Scoped per campaign when a campaign id is passed (so a new game never inherits the previous
// campaign's played vignettes), while unscoped calls stay session-wide for callers/tests without one.
const playedGlobal = new Set<MomentFilm>();
const playedByCampaign = new Map<string, Set<MomentFilm>>();

/** Each vignette plays once per campaign (or once per session when called without a campaign id). */
export const momentFilm = (kind: MomentFilm, campaign?: string): string | null => {
  if (playedGlobal.has(kind)) return null;
  if (campaign !== undefined && playedByCampaign.get(campaign)?.has(kind)) return null;
  return filmUrl(kind);
};

export const finishMomentFilm = (kind: MomentFilm, campaign?: string): void => {
  if (campaign === undefined) {
    playedGlobal.add(kind);
    return;
  }
  let set = playedByCampaign.get(campaign);
  if (!set) {
    set = new Set();
    playedByCampaign.set(campaign, set);
  }
  set.add(kind);
};

/** Tests only. */
export const resetMomentFilms = (): void => {
  playedGlobal.clear();
  playedByCampaign.clear();
};
