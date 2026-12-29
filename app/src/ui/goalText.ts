/** The Yam Relay Station's build card in plain words: what it opens, and the one-per-empire rule. */
export const HALL_CARD_TEXT = 'Every empire crosses all your land at Peace · one per empire, rebuilt only if destroyed';

/** The core's reason for a Station that already stands (here or in another of your cities): the card reads as Built, not as a wait. */
export const hallStands = (reason: string) => reason.startsWith('The Yam Relay Station already stands in');
