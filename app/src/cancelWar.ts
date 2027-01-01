// Taking back a War declared this turn. Every Cancel for one uses this.
import { canEnter, peacefulAt, queuedWarTeams, withQueuedWars } from './diplomacy';
import { nameIfMet } from './empires';
import { tileIndex } from './hex';
import { answerDecision } from './notice';
import { counted } from './plural';
import { withThe } from './resources';
import { useGame } from './store';
import type { Hex, Order, PlayerView, TeamId } from './types';

const aim = (o: Order): Hex | null => (o.type === 'RangedAttack' || o.type === 'AirStrike' ? o.target : o.type === 'MoveUnit' || o.type === 'MoveUnitPath' ? o.to : null);

/** The orders without the War on `team`, and without the attacks and moves that only that War allows. */
export function withoutWar(view: PlayerView, orders: Order[], team: TeamId): Order[] {
  const rest = orders.filter((o) => !(o.type === 'DeclareWar' && o.against === team));
  const war = withQueuedWars(view, queuedWarTeams(view, orders)), peace = withQueuedWars(view, queuedWarTeams(view, rest));
  const open = (v: PlayerView, h: Hex) => !peacefulAt(v, h) && canEnter(v, 'Scout', v.tiles[tileIndex(h, v.width, v.height)]?.owner ?? null);
  return rest.filter((o) => { const at = aim(o); return !at || open(peace, at) || !open(war, at); });
}

/** Cancels it, confirmed over the map with Undo. */
export function cancelWar(team: TeamId): void {
  const s = useGame.getState(), view = s.views?.[s.seat], orders = s.orders[s.seat] ?? [];
  if (!view) return;
  const dropped = orders.length - withoutWar(view, orders, team).length - 1;
  answerDecision(`War on ${withThe(nameIfMet(view, team))} cancelled${dropped > 0 ? `, with ${counted(dropped, 'order')} that needed it` : ''}`, (os) => withoutWar(view, os, team));
}
