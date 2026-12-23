// What a phone moment plate says (docs/design/phone-native/02-spec.md, section 12): a kicker, a title and at most
// three lines. Pure: the words come from the same models the desktop takeovers read; this module only picks and
// shortens them for a phone.
import type { EraUpCard } from '../../celebrate/eraUp';
import type { Moment } from '../../celebrate/moments';
import type { Box, ScoreCheckCard } from '../../celebrate/scoreCheckCards';
import { ERA_NAMES, eraWords } from '../../data';

/** The phone draws every card the moment lane shows (`PhoneMoment.tsx`): the held ones as plates, a technology's unlocks,
 *  a VP scored and the raid film full screen, and a timed card as a strip in the notices column (`shell/Notices.tsx`). A minor card only counts. */
export function phoneDraws(card: Moment): boolean {
  return card.tier !== 'minor';
}

/** A world wonder's kicker: what it is, where, and what it scores ("World wonder · Bern · +1 VP while you hold it"). */
export function wonderKicker(card: Moment): string {
  const vp = card.effect.split(' · ').find((part) => /\bVP\b/.test(part));
  return [card.kicker ?? 'World wonder built', card.place, vp].filter(Boolean).join(' · ');
}

/** A natural wonder card's lines: the reward (or that it is already claimed), then its bonus and how it is earned. */
export function naturalWonderLines(card: Moment): string[] {
  const gained = card.gains?.length ? card.gains.map((g) => g.text).join(', ') : card.effect;
  return [gained, ...card.details].filter(Boolean).slice(0, 3);
}

/** One cell run on the score check's VP track: `span` cells wide (a 2 VP card is one wide box). */
export interface VpBox { state: 'kept' | 'held' | 'new' | 'open'; span: number; face: Pick<Box, 'mark' | 'icon' | 'star'>; title: string }

/**
 * Your VP as the target's boxes (ten in a standard game): kept for good first, then held, then the new Age card outlined
 * (filled once paid), then what is still open. A box worth 2 VP spans two cells, so the boxes add up to the VP.
 */
export function vpBoxes(card: ScoreCheckCard): VpBox[] {
  const freshPaid = !!card.board.fresh?.paid;
  const all = card.lines.flatMap((l) => l.boxes);
  const take = (pred: (b: Box) => boolean, state: VpBox['state']) => all.filter(pred).map((b) => ({ state, span: b.span ?? 1, face: { mark: b.mark, icon: b.icon, star: b.star }, title: b.title }));
  const out: VpBox[] = [
    ...take((b) => b.state === 'kept' || (b.state === 'new' && freshPaid), 'kept'),
    ...take((b) => b.state === 'held', 'held'),
    ...take((b) => b.state === 'new' && !freshPaid, 'new'),
  ];
  const fitted: VpBox[] = [];
  let used = 0;
  for (const b of out) {
    if (used >= card.target) break;
    const span = Math.min(b.span, card.target - used);
    fitted.push({ ...b, span });
    used += span;
  }
  for (; used < card.target; used++) fitted.push({ state: 'open', span: 1, face: {}, title: 'Still to win' });
  return fitted;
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
