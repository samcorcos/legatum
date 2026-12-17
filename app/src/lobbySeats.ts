// How the Single Player setup names its seats and numbers its teams, shared by the old phone seats
// (screens/lobby/PhoneSoloSeats.tsx) and the phone-native setup (mobile/pregame/SoloSetup.tsx). No JSX.
import { FACTION_INFO } from './data';
import { MAX_PLAYERS } from './gameSetup';
import type { Lobby } from './lobby';

/** Teams are on when any two empires share one. */
export const sharedTeams = (l: Lobby): boolean => new Set(l.slots.map((s) => s.team)).size < l.slots.length;

/** The number a team is shown with: teams in order of first appearance, 1, 2, 3 with no gaps (ids can skip). */
export const teamLabels = (l: Lobby) => {
  const order: number[] = [];
  for (const s of l.slots) if (!order.includes(s.team)) order.push(s.team);
  return (team: number) => { const i = order.indexOf(team); return i < 0 ? order.length + 1 : i + 1; };
};

/** How many teams the empires are in. */
export const teamCount = (l: Lobby): number => new Set(l.slots.map((s) => s.team)).size;

/** Every AI: the player watches. Then nothing says you, your or opponent. */
export const watchingAll = (l: Lobby): boolean => l.slots[0]?.kind !== 'you';

/** A seat in a sentence ("Team for Sparta", "Remove opponent 2"): its people once chosen, never "you" while watching. */
export function seatName(l: Lobby, i: number): string {
  const f = l.slots[i]?.faction ?? 'Random';
  const watching = watchingAll(l);
  if (!watching && i === 0) return 'your empire';
  if (f !== 'Random') return FACTION_INFO[f].name;
  return watching ? `empire ${i + 1}` : `opponent ${i}`;
}

/** A seat at the start of a label ("Opponent 2 faction", "Your team", "Empire 3 team"). */
export const seatLabel = (l: Lobby, i: number): string => watchingAll(l) ? `Empire ${i + 1}` : i === 0 ? 'Your' : `Opponent ${i}`;

const used = (l: Lobby, team: number) => l.slots.some((s) => s.team === team);

/** The teams a seat can join: every team in use, in display order, then one unused id as a new team. A seat alone
 * on its team is offered only the teams in use (its own already is a team of one). */
export function sheetTeams(l: Lobby, seat: number): { team: number; isNew: boolean }[] {
  const order: number[] = [];
  for (const s of l.slots) if (!order.includes(s.team)) order.push(s.team);
  let fresh = 0;
  while (order.includes(fresh)) fresh++;
  if (fresh < MAX_PLAYERS) order.push(fresh);
  const own = l.slots[seat]?.team;
  return order.filter((t) => used(l, t) || l.slots.some((s, i) => i !== seat && s.team === own)).map((team) => ({ team, isNew: !used(l, team) }));
}
