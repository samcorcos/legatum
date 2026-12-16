// What a phone moment plate says (docs/design/phone-native/02-spec.md, section 12): a kicker, a title and at most
// three lines. Pure: the words come from the same models the desktop takeovers read; this module only picks and
// shortens them for a phone.
import type { EraUpCard } from '../../celebrate/eraUp';
import type { Moment } from '../../celebrate/moments';
import type { Box, ScoreCheckCard } from '../../celebrate/scoreCheckCards';

/** The phone plate draws these held moments; every other card keeps its place in the moment lane. */
export function phoneDraws(card: Moment): boolean {
  return !!(card.wonder || card.naturalWonder || card.meeting || card.unitIntro || card.naming || card.eraUp || card.scoreCheck);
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

/** The era-up's last line: how far the next era is. */
export function eraProgress(card: EraUpCard): string {
  const remaining = card.techs.filter((t) => !t.known).length;
  if (remaining === 0) return 'Every technology of this era is already known.';
  return card.techs.length === 1 ? 'Finish its one technology to enter the next era.' : `Finish all ${card.techs.length} technologies to enter the next era: ${remaining} to go.`;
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
export const eraTitle = (name: string): string => `The ${name}${/\bAge$/.test(name) ? '' : ' Era'}`;
