// What a people's roster tile and card say: one place for the words, read by the phone's roster and card
// (PeopleRoster.tsx, FactionPager.tsx) and written out for the native iPhone app (peopleCardExport.test.ts).
// Every rule line comes from factionSheets.ts and data.ts.
import { FACTIONS, FACTION_GOAL, FACTION_INFO, factionGoalTerms, factionGoalVp } from '../../data';
import { FACTION_SHEETS } from '../../factionSheets';
import type { FactionChoice } from '../../lobby';

/** Roster order: Random first, then starter peoples, then paid peoples. */
export const ROSTER_CHOICES: FactionChoice[] = [
  'Random',
  ...FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'starter'),
  ...FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'paid'),
];

/** The link under a people's lines, to the peoples' chapter of How to Play. */
export const RULES_LINK = 'Full rules in How to Play';

export interface PeopleCard {
  id: FactionChoice;
  name: string;
  /** Three words on the tile. */
  identity: string;
  /** The line under the name, in its quotation marks; none for Random. */
  motto: string | null;
  beta: boolean;
  /** Random's one line, in place of strengths. */
  note: string | null;
  strengths: string[];
  price: string | null;
  goal: { name: string; terms: string } | null;
  /** The filled button for the player's own seat, and for any other. */
  play: string;
  choose: string;
}

/** A people's card: two strengths and one price at most; the rows shown as painted pieces are left out. */
export function peopleCard(f: FactionChoice): PeopleCard {
  if (f === 'Random') {
    return {
      id: f, name: 'Random people', identity: 'A surprise', motto: null, beta: false,
      note: 'You get any people except a beta one, chosen when the game begins.', strengths: [], price: null, goal: null,
      play: 'Play a random people', choose: 'Choose a random people',
    };
  }
  const { name, motto } = FACTION_INFO[f];
  const sheet = FACTION_SHEETS[f];
  const pairs = sheet.pairs.filter((p) => !p.onCard);
  return {
    id: f, name, identity: sheet.identity, motto: `“${motto}”`, beta: sheet.beta === true, note: null,
    strengths: pairs.flatMap((p) => p.strength ? [p.strength] : []).slice(0, 2),
    price: pairs.find((p) => p.price)?.price ?? null,
    goal: factionGoalVp(f) > 0 ? { name: FACTION_GOAL[f].name, terms: factionGoalTerms(f) } : null,
    play: `Play as ${name}`, choose: `Choose ${name}`,
  };
}
