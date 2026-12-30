// Opening the Declare War confirmation from a race surface (the race strip):
// alone, or joining the coalition against a runaway leader with Alliance offers to its enemies. Pure: no JSX.
import { unqueuedTeams } from './diplomacy';
import { useGame } from './store';
import type { PlayerView } from './types';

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
