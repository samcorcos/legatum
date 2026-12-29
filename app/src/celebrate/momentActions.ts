// What a held moment's buttons do, and the words they share, for the desktop takeovers (`MomentLane.tsx`,
// `EraUpTakeover.tsx`, `MeetingTakeover.tsx`, `NamingCeremony.tsx`) and the phone plates (`mobile/moments/`).
// No JSX: one rule, two presentations.
import type { EmpireLocation } from '../empires';
import { openMissions } from '../missions/state';
import { useGame } from '../store';
import type { EraUpCard } from './eraUp';
import type { Moment } from './moments';
import type { UnlockCard } from './unlockCard';
import type { NamingCard } from './naming';

/** After a film ends, how long Esc and Return are held back from the card (its title is in by then). */
export const FILM_SETTLE_MS = 600;

/** Open the research screen (a card's "Choose research"). */
export function chooseResearch(): void {
  // Drop automatic news, but keep the report the player asked for behind this card.
  const { reportOpen, report, seat, heldReportRequest, set } = useGame.getState();
  const requested = heldReportRequest?.report === report && heldReportRequest.seat === seat;
  set({ reportOpen: reportOpen && requested, techOpen: true });
}

/** The era-up's primary action (Return): open the research screen when nothing is set, else nothing. */
export function activateEraUp(card: EraUpCard): void {
  if (card.primary === 'research') chooseResearch();
}

/** A technology's unlock card primary (Return): open the city that builds the unlock first, else pick research, else nothing. */
export function activateUnlock(card: UnlockCard): void {
  const s = useGame.getState();
  if (card.primary === 'show' && card.show) {
    s.set({ reportOpen: false, techOpen: false });
    s.select({ kind: 'city', id: card.show.city }, true);
  } else if (card.primary === 'research') chooseResearch();
}

/**
 * A moment card's one primary (Return): the decision the event leaves (a lost wonder race: choose
 * what the city builds), else the place it happened, else Continue. The turn report is one key away (L).
 * The place is shown clear of the panels: the report the card held back can open with the same press.
 */
export function momentPrimary(card: Moment): { label: string; act(): void } {
  const s = useGame.getState();
  if (card.choose !== undefined) {
    const city = card.choose;
    return { label: 'Choose production', act: () => { s.set({ reportOpen: false }); s.select({ kind: 'city', id: city }, true); } };
  }
  if (card.chapter) return { label: 'See your missions', act: () => openMissions({ slot: { chapter: card.chapter!.missions[0]!.chapter, route: 1 } }) };
  if (card.wonder) return { label: 'Continue', act: () => { if (card.at) s.jumpTo(card.at, true); } };
  if (card.at) { const at = card.at; return { label: 'Show on map', act: () => s.jumpTo(at, true) }; }
  return { label: 'Continue', act: () => {} };
}

/**
 * Closing first contact with Continue (or Return) takes the map to where you met them, so you see where they are: the
 * place `empireLocation` chose (their nearest seen city, else their unit). The map glides there, or cuts under reduced
 * motion. Esc closes it without moving the map, and Diplomacy opens the panel instead.
 */
export function showMeetingPlace(meeting: NonNullable<Moment['meeting']>): void {
  if (meeting.where) useGame.getState().jumpTo(meeting.where.at, true);
}

/** After the naming ceremony: the named unit, selected on the map so its new ribbon is in view. */
export function showNamedUnit(card: NamingCard) {
  const s = useGame.getState();
  s.jumpTo(card.at);
  s.select({ kind: card.air ? 'air' : 'unit', id: card.unit });
}

const DIRECTION: Record<EmpireLocation['direction'], string> = {
  N: 'north', NE: 'north-east', E: 'east', SE: 'south-east', S: 'south', SW: 'south-west', W: 'west', NW: 'north-west',
};

/** Where they are, in one line: "Their city Roma lies 9 tiles north-east of Athens." */
export function whereLine(where: EmpireLocation | null): string | null {
  if (!where) return null;
  if (where.from === null) return where.kind === 'city' ? `You have seen their city ${where.name}.` : `You have seen their ${where.name}.`;
  const off = where.tiles === 0 ? `in ${where.from}` : `${where.tiles} ${where.tiles === 1 ? 'tile' : 'tiles'} ${DIRECTION[where.direction]} of ${where.from}`;
  return where.kind === 'city' ? `Their city ${where.name} lies ${off}.` : `Their ${where.name} was seen ${off}.`;
}

/**
 * The faction sheet speaks to the people's own player ("Your units get +1 move"); on a rival's plate the same line
 * speaks about them ("Their units get +1 move"), and advice meant for their own player (": switch it to Grow ...")
 * is cut. One wording per rule: the sheet's, turned to the third person.
 */
export function asTheirs(text: string): string {
  return text
    .replace(/: (?:switch|build|use|keep|move|choose|train)\b[^.]*\./gi, '.')
    .replace(/\b(?!(?:if|when|until|unless|that|and|but|so|or)\b)(\w+) you\b/g, '$1 them')
    .replace(/\bYour\b/g, 'Their').replace(/\byour\b/g, 'their')
    .replace(/\bYou\b/g, 'They').replace(/\byou\b/g, 'they');
}
