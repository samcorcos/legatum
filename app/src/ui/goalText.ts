/** The Yam Relay Station's build card in plain words: the road network and the one-per-empire rule. */
export const HALL_CARD_TEXT = 'Links cities by road · one per empire, rebuilt only if destroyed';

/** The core's reason for a Station that already stands (here or in another of your cities): the card reads as Built, not as a wait. */
export const hallStands = (reason: string) => reason.startsWith('The Yam Relay Station already stands in');
