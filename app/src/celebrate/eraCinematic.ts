// The era cinematics (the immutable R2 manifest): a short film that plays full screen before the era takeover's
// card. Unlike the paintings there is no fallback: an era without its own film goes straight to the card.
import { CITY_ERAS } from '../map/cityArt';
import { currentCampaign } from '../store';
import { filmUrl } from './filmManifest';

/** The film for a 0-based era, or null when that era has none yet. */
export function eraCinematic(era: number): string | null {
  const name = CITY_ERAS[Math.round(era)];
  return name ? filmUrl(name) : null;
}

// A film plays once per era per campaign: reopening the takeover shows its card, not the film,
// and starting a new campaign never inherits the previous campaign's played set.
const playedByCampaign = new Map<string, Set<number>>();
const scopeOf = (campaign?: string) => campaign ?? currentCampaign();

export const eraFilmPlayed = (era: number, campaign?: string): boolean =>
  playedByCampaign.get(scopeOf(campaign))?.has(Math.round(era)) ?? false;

export const markEraFilmPlayed = (era: number, campaign?: string): void => {
  const scope = scopeOf(campaign);
  let set = playedByCampaign.get(scope);
  if (!set) {
    set = new Set();
    playedByCampaign.set(scope, set);
  }
  set.add(Math.round(era));
};

/** Tests only: forget which films have played. */
export const resetEraFilms = (): void => { playedByCampaign.clear(); };
