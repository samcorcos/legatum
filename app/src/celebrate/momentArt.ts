// A moment card's picture, shared by the desktop moment card (`MomentLane.tsx`) and the phone's moment strip and plates
// (`mobile/moments/PhoneMoment.tsx`): its own painting (a wonder, a resource, a unit, a building), and the small
// celebration vignette a timed card carries (a city founded, a camp cleared, a ruin explored). No JSX.
import { resourceArtUrl } from '../icons';
import { unitMiniatureUrl } from '../unitArt';
import { buildingArtSlug, slugUrl } from '../unlockArt';
import type { Emblem, Moment } from './moments';

const vignettes: Partial<Record<Emblem, string>> = {
  founded: 'moment-founded', growth: 'moment-growth', camp: 'moment-camp-cleared',
  ruin: 'moment-ruin-explored', milestone: 'moment-milestone', greatwork: 'moment-greatwork',
  captured: 'moment-captured', tech: 'moment-tech',
};
const vignetteFiles = import.meta.glob('../assets/art/celebrations/moment-*-104.png', { eager: true, query: '?url', import: 'default' }) as Record<string, string>;

/** The 104 px celebration vignette for a card's emblem (a lost capture or great work has its own), or null. */
export function vignetteFor(card: Moment): string | null {
  if (card.emblem === 'tech' && !card.partner) return null;
  const name = card.loss && (card.emblem === 'captured' || card.emblem === 'greatwork') ? 'moment-lost' : card.emblem && vignettes[card.emblem];
  return name ? vignetteFiles[`../assets/art/celebrations/${name}-104.png`] ?? null : null;
}

/** The card's own painting, at 256 px: its art, else its resource, unit or building. */
export function momentPicture(card: Moment): string | null {
  return card.art ?? (card.resource ? resourceArtUrl(card.resource, 256) : null) ?? (card.unit ? unitMiniatureUrl(card.unit.kind, card.unit.faction) : null)
    ?? (card.artSlug ? slugUrl(card.artSlug, 256) : null)
    ?? (card.building ? slugUrl(buildingArtSlug(card.building, card.faction), 256) ?? slugUrl(buildingArtSlug(card.building), 256) : null);
}
