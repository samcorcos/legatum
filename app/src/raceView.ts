// The Victory race in words, for every surface that draws it (the race panel and Score ledger): an empire's relation as its race row says it, the hold countdown's wording, and what each empire scores
// with, one line per way to score. Pure: no JSX, no store.
import { relationWith, warDeclaration } from './diplomacy';
import { declaredWarTeams, UNKNOWN_EMPIRE } from './empires';
import { acceptedOrders } from './orders';
import { pluralName, upperFirst } from './plural';
import { withThe } from './resources';
import type { Order, OrderError, PlayerView } from './types';
import { type VpRow } from './vpModel';

/** What a race row says about the relation with its empire: a pin on the roundel, the words in its tooltip and name. */
export interface RowRelation { kind: 'war' | 'peace' | 'alliance'; declared?: boolean; isNew?: boolean; text: string; title: string }

/** A seat's relation with a rival team, as its race row shows it. */
export function rowRelation(
  view: PlayerView,
  row: VpRow,
  orders: readonly Order[],
  errors: readonly OrderError[],
  newWars?: readonly { kind: string; team?: number }[],
): RowRelation | null {
  if (row.isMine || row.team === view.team) return null;
  const relation = relationWith(view, row.team);
  const declaredWar = relation?.state !== 'War' && declaredWarTeams(orders, errors).includes(row.team);
  if (declaredWar) {
    // A surprise war starts this turn; one that breaks an Alliance starts next turn (the War plate says the same).
    const war = warDeclaration(view, row.team);
    const starts = 'action' in war && war.action.effective_turn > view.turn ? `It starts on turn ${war.action.effective_turn}.` : 'It starts this turn.';
    return { kind: 'war', declared: true, text: row.unmet ? 'War queued' : 'War declared', title: `Your declaration of War. ${starts}` };
  }
  const state = relation?.state ?? 'War';
  // An Alliance offer queued this turn shows on the empire's row too (the coalition strip queues them).
  if (state === 'Peace' && acceptedOrders(orders, errors).some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === row.team)) {
    return { kind: 'peace', text: 'Alliance offered', title: 'At Peace. Your Alliance offer, which they answer next turn' };
  }
  const isNew = state === 'War' && !!newWars?.some((a) => a.kind === 'war' && a.team === row.team);
  const guarantee = !relation?.security && (relation?.guarantee_until ?? 0) > view.turn ? ` ≤${relation!.guarantee_until - 1}` : '';
  return {
    kind: state.toLowerCase() as RowRelation['kind'], isNew,
    text: `${state}${isNew ? ' · new' : ''}${guarantee}`,
    title: relation?.security ? `Alliance protected until turn ${relation.security.protected_until}` : relation?.guarantee_until ? `Peace guaranteed through turn ${relation.guarantee_until - 1}` : state,
  };
}

/** Whether a rival's name takes a plural verb: several peoples, or one named in the plural ("Mongols win"). Read from the name, which still lists a fallen team-mate; `members` doesn't. */
export const rowIsPlural = (row: Pick<VpRow, 'label' | 'unmet'>) => !row.unmet && pluralName(row.label);

/** When a hold wins, in words: "in 7 turns", "in 1 turn", "this turn". */
export const holdWhen = (left: number): string => (left === 0 ? 'this turn' : `in ${left} turn${left === 1 ? '' : 's'}`);

/** The countdown wording, one place: "You win in 7 turns" / "Rome wins in 1 turn" / "The Mongols win this turn". */
export function holdWords(row: VpRow): string {
  const wins = rowIsPlural(row) ? 'win' : 'wins';
  // An unmet holder's name is not public: only its VP is.
  return `${row.isMine ? (row.members.length > 1 ? 'Your team wins' : 'You win') : `${upperFirst(row.unmet ? UNKNOWN_EMPIRE : withThe(row.label))} ${wins}`} ${holdWhen(row.hold!.left)}`;
}

/** The countdown with the fact first, for a narrow strip that must never cut it: "Wins in 7 turns", "You win in 1 turn". */
export function holdHeadline(row: VpRow): string {
  return `${row.isMine ? (row.members.length > 1 ? 'Your team wins' : 'You win') : 'Wins'} ${holdWhen(row.hold!.left)}`;
}

/** An army this many times yours or more reads red (cf. Civ 6's rival list: a threat is visible at a glance). */
export const STRONG_ARMY_RATIO = 1.5;

export interface RivalStats { gold: number; army: number; cities: number; science: number }

/** A team's public numbers: its members' Gold, army, cities and Science per turn added up. */
export function teamStats(view: PlayerView, row: VpRow): RivalStats {
  const members = view.players.filter((p) => row.members.some((m) => m.id === p.id));
  const sum = (f: (p: (typeof members)[number]) => number | undefined) => members.reduce((n, p) => n + (p.alive ? f(p) ?? 0 : 0), 0);
  return { gold: sum((p) => p.gold), army: sum((p) => p.army), cities: sum((p) => p.cities), science: sum((p) => p.science) };
}
