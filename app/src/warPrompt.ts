// Opening the Declare War confirmation from a race surface (the desktop race strip, the phone's Race and empire pages):
// alone, or joining the coalition against a runaway leader with Alliance offers to its enemies. Pure: no JSX.
import { unqueuedTeams } from './diplomacy';
import { empireTitle, headNameIfMet } from './empires';
import { joinButtonLabel, pactAgainst, type CoalitionTarget } from './rivalWin';
import { useGame } from './store';
import type { Order, PlayerView, TeamId } from './types';
import { withThe } from './resources';

/** Opens the Declare War dialog for `team` (the same confirmation as an attack on its city), with no attack attached. */
export function openDeclareWar(view: PlayerView, team: number) {
  const s = useGame.getState();
  s.set({ vpExpanded: false, warPrompt: { seat: s.seat, view, unit: null, target: null, team } });
}

/**
 * The empires that Declare War and join offers an Alliance to: those already at War with the rival whom you may ally
 * with, minus any you already have a diplomacy order toward, so joining never replaces an offer you set yourself.
 */
export function useCoalitionAllies(view: PlayerView | null, rival: { offers: { team: number }[]; declare?: unknown } | null): number[] {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const canDeclare = !!rival?.declare && typeof rival.declare === 'object' && 'action' in rival.declare;
  return view && rival && canDeclare ? unqueuedTeams(view, orders, rival.offers.map((o) => o.team)) : [];
}

/** Opens the Declare War dialog for `team` with Alliance offers to `allies` queued alongside: joining the coalition against it. */
export function openJoinCoalition(view: PlayerView, team: number, allies: number[]) {
  const s = useGame.getState();
  s.set({ vpExpanded: false, warPrompt: { seat: s.seat, view, unit: null, target: null, team, allies } });
}


/** What the phone Race page's dock offers against a runaway leader: the same choices as the desktop coalition strip. */
export type CoalitionMove =
  | { kind: 'queued'; lines: { name: string; when: string; cancel: (orders: Order[]) => Order[] }[] }
  | { kind: 'pledge'; label: string; pledge: (orders: Order[]) => Order[] }
  | { kind: 'declare'; label: string }
  | { kind: 'blocked'; why: string };

/**
 * The one move against `rival`: a queued War or pledge (with its Cancel), the coalition pledge when nobody is there to
 * ally with yet, else declaring War (with Alliance offers to its enemies, `allies`), else why you cannot now.
 */
export function coalitionMove(view: PlayerView, rival: CoalitionTarget, allies: readonly TeamId[], orders: readonly Order[]): CoalitionMove | null {
  const people = headNameIfMet(view, rival.team);
  const declared = orders.some((o) => o.type === 'DeclareWar' && o.against === rival.team);
  const pledge = orders.find((o) => o.type === 'Coalition' && o.against === rival.team);
  if (declared || pledge) {
    const warTurn = rival.declare && 'action' in rival.declare ? rival.declare.action.effective_turn : null;
    const lines: { name: string; when: string; cancel: (orders: Order[]) => Order[] }[] = [];
    if (declared) lines.push({ name: `War on ${withThe(empireTitle(view, rival.team))}`, when: warTurn === null || warTurn === view.turn ? 'starts this turn' : `starts turn ${warTurn}`,
      cancel: (list) => list.filter((o) => !(o.type === 'DeclareWar' && o.against === rival.team)) });
    for (const o of orders) if (o.type === 'ProposeTreaty' && o.kind === 'Alliance' && rival.offers.some((x) => x.team === o.to)) {
      const to = o.to;
      lines.push({ name: `Alliance offered to ${headNameIfMet(view, to)}`, when: 'they answer next turn', cancel: (list) => list.filter((x) => !(x.type === 'ProposeTreaty' && x.kind === 'Alliance' && x.to === to)) });
    }
    if (pledge && pledge.type === 'Coalition') lines.push({ name: pledge.join ? 'Joining the coalition' : 'Leaving the coalition', when: 'starts next turn', cancel: (list) => list.filter((x) => x.type !== 'Coalition') });
    return { kind: 'queued', lines };
  }
  const pact = pactAgainst(view, rival.team);
  const member = !!pact?.members.includes(view.team);
  if (pact && !member && !pact.join_blocked && !allies.length) {
    return { kind: 'pledge', label: 'Join the coalition', pledge: (list) => [...list.filter((o) => o.type !== 'Coalition'), { type: 'Coalition', against: rival.team, join: true }] };
  }
  if (rival.declare && 'action' in rival.declare) return { kind: 'declare', label: joinButtonLabel(view, rival.team, allies, orders) };
  if (rival.declare && 'blocked' in rival.declare) return { kind: 'blocked', why: `You cannot declare War on ${people} now: ${rival.declare.blocked}` };
  return null;
}
