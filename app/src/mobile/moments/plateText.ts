// What a phone moment plate says (docs/design/phone-native/02-spec.md, section 12): a kicker, a title and at most
// three lines. Pure: the words come from the same models the desktop takeovers read; this module only picks and
// shortens them for a phone.
import type { EraUpCard } from '../../celebrate/eraUp';
import type { Moment } from '../../celebrate/moments';
import { ERA_NAMES, eraWords } from '../../data';

/** The phone draws every card the moment lane shows (`PhoneMoment.tsx`): the held ones as plates, a technology's unlocks,
 *  a VP scored and the raid film full screen, and a timed card as a strip in the notices column (`shell/Notices.tsx`). A minor card only counts. */
export function phoneDraws(card: Moment): boolean {
  return card.tier !== 'minor';
}

/** A world wonder's kicker: what it is and where ("World wonder · Bern"). */
export const wonderKicker = (card: Moment): string => [card.kicker ?? 'World wonder built', card.place].filter(Boolean).join(' · ');

/** A natural wonder card's lines: the reward (or that it is already claimed), then its bonus and how it is earned. */
export function naturalWonderLines(card: Moment): string[] {
  const gained = card.gains?.length ? card.gains.map((g) => g.text).join(', ') : card.effect;
  return [gained, ...card.details].filter(Boolean).slice(0, 3);
}

/** The era-up's last line: how far the next era is ("5 of its 6 technologies still to research."). */
export function eraProgress(card: EraUpCard): string {
  const remaining = card.techs.filter((t) => !t.known).length;
  if (remaining === 0) return 'Every technology of this era is already known.';
  return card.techs.length === 1 ? 'Its one technology is still to research.' : `${remaining} of its ${card.techs.length} technologies still to research.`;
}

/** "Knight, Castle and 4 more": the era's new pieces in one line, at most three named. */
export function eraBrings(card: EraUpCard): string | null {
  if (!card.brings.length) return null;
  const named = card.brings.slice(0, 3).map((b) => b.name);
  const more = card.brings.length - named.length;
  if (more > 0) return `New: ${named.join(', ')} and ${more} more.`;
  return `New: ${named.length > 1 ? `${named.slice(0, -1).join(', ')} and ${named[named.length - 1]}` : named[0]}.`;
}

/** "The Industrial Era", but "The Machine Age" for an era whose name is already an Age. */
export const eraTitle = (name: string): string => `The ${eraWords(name).replace(/ era$/, ' Era')}`;

const sentence = (text: string) => (/[.!?]$/.test(text) ? text : `${text}.`);
/** "the Industrial era" in a unit's description is the Industrial Era; "the Machine age" is the Machine Age. */
const eraNamed = (text: string) => ERA_NAMES.reduce((t, name) => t.replace(new RegExp(`\\b${name.replace(/ Age$/, '')} (?:age|era)\\b`, 'g'), /\bAge$/.test(name) ? name : `${name} Era`), text);

/**
 * A first unit's lines: what it is for, then what it does. A clause of the first that the second already says
 * ("beats mounted units" beside "+40% strength against mounted units") is dropped.
 */
export function unitLines(summary: string, description: string): string {
  const said = description.toLowerCase();
  const clauses = summary.replace(/[.!?]$/, '').split('; ');
  const kept = clauses.filter((c, i) => i === 0 || !said.includes(c.toLowerCase().split(' ').slice(-2).join(' ')));
  return eraNamed([sentence(kept.join('; ')), description].filter(Boolean).join(' '));
}
