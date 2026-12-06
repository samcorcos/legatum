// Payable World Age cards for the turn report. The live card and score models are in ageCards.ts and vpModel.ts.
import { ageCards, priceWords, type AgeCard } from './ageCards';
import type { PlayerView } from './types';

/**
 * The cards whose price you can pay as of this turn and could not a turn ago (or that are new this turn and payable at
 * once), for the report. Only the first turn, so the line never repeats.
 */
export function newlyPayable(before: PlayerView | null, after: PlayerView): AgeCard[] {
  const was = before ? ageCards(before) : [];
  return ageCards(after).filter((c) => c.status === 'ready' && was.find((w) => w.era === c.era)?.status !== 'ready');
}

/** "450 Gold for 1 VP": a card's price and its worth, for a report line. */
export const priceForVp = (c: AgeCard): string => `${c.price ? priceWords(c.price) : 'its price'} for ${c.vp} VP`;
