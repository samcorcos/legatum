// Taking back a War declared this turn. Every Cancel for one uses this.
import { peacefulAt, warDeclaration } from './diplomacy';
import { nameIfMet } from './empires';
import { answerDecision } from './notice';
import { counted } from './plural';
import { withThe } from './resources';
import { useGame, type State } from './store';
import type { Hex, Order, OrderError, PlayerView, TeamId } from './types';

type Verdict = NonNullable<State['hostVerdict']>;
type Check = (orders: Order[]) => OrderError[];
const aim = (o: Order): Hex | null => (o.type === 'RangedAttack' || o.type === 'AirStrike' ? o.target : o.type === 'MoveUnit' || o.type === 'MoveUnitPath' ? o.to : null);

/** Everyone a declaration on `team` puts you at War with, whether it starts this turn or the next. */
function warsOf(view: PlayerView, team: TeamId): TeamId[] {
  const war = warDeclaration(view, team);
  return [team, ...('action' in war ? war.action.new_wars ?? [] : []).filter((w) => w.enemy === view.team).map((w) => w.team)];
}

const refusedAt = (errors: readonly OrderError[], i: number) => errors.some((e) => e.index === i);

/** `orders` without those the engine refuses now and did not refuse before (`was`). */
function withoutRefused(orders: Order[], check: Check, was: readonly Order[]): Order[] {
  for (;;) {
    const bad = check(orders), kept = orders.filter((o, i) => was.includes(o) || !refusedAt(bad, i));
    if (kept.length === orders.length) return orders;
    orders = kept;
  }
}

/** The orders without the War on `team`, its attacks, and whatever the engine (`check`) then refuses. */
export function withoutWar(view: PlayerView, orders: Order[], team: TeamId, check: Check): Order[] {
  const rest = orders.filter((o) => !(o.type === 'DeclareWar' && o.against === team));
  const still = rest.flatMap((o) => (o.type === 'DeclareWar' ? warsOf(view, o.against) : []));
  const over = warsOf(view, team).filter((t) => !still.includes(t));
  const before = check(orders), was = orders.filter((_, i) => refusedAt(before, i));
  // The engine lets a unit walk up to an ally, so an attack planned on one is found here.
  return withoutRefused(rest.filter((o) => { const at = aim(o), them = at && peacefulAt(view, at); return !them || !over.includes(them.team); }), check, was);
}

/** Whether the host's verdict is about this list. Resting Fighters go to it after the orders (`withAirHealing`). */
const judges = (v: Verdict, turn: number, orders: Order[]): boolean => v.turn === turn && v.orders.slice(orders.length).every((o) => o.type === 'AirHeal')
  && JSON.stringify(v.orders.slice(0, orders.length)) === JSON.stringify(orders);

/** Cancels it, confirmed over the map with Undo. */
export function cancelWar(team: TeamId): void {
  const s = useGame.getState(), { client, seat } = s, view = s.views?.[seat], before = s.orders[seat] ?? [];
  if (!view || !client) return;
  const text = (left: Order[]) => {
    const dropped = before.length - left.length - 1;
    return `War on ${withThe(nameIfMet(view, team))} cancelled${dropped > 0 ? `, with ${counted(dropped, 'order')} that needed it` : ''}`;
  };
  let left = withoutWar(view, before, team, (orders) => client.validate(view.me, orders));
  if (!answerDecision(text(left), () => left) || client.kind !== 'remote') return;
  // Online the host checks the orders, and answers each list in turn. An order it took with the War and refuses without it goes
  // too, under the same Undo. Any other order it refuses stays, for the player to fix.
  let seen = s.hostVerdict, allowed = seen && judges(seen, view.turn, before) ? seen : null;
  const check = new Promise<void>((done) => {
    const stop = useGame.subscribe((now) => {
      const end = () => { stop(); if (now.hostCheck === check) useGame.setState({ hostCheck: null }); done(); };
      if (now.client !== client || now.net?.conn !== 'open' || now.orders[seat] !== left) return end();
      const verdict = now.hostVerdict;
      if (!verdict || verdict === seen) return;
      seen = verdict;
      if (judges(verdict, view.turn, before)) allowed = verdict;
      if (!verdict.last || !judges(verdict, view.turn, left)) return;
      const took = allowed ? before.filter((_, i) => !refusedAt(allowed!.errors, i)) : [];
      const kept = left.filter((o, i) => !took.includes(o) || !refusedAt(verdict.errors, i));
      if (kept.length === left.length) return end();
      left = kept; // Sent in its turn: the host answers that list next.
      answerDecision(text(kept), () => kept);
      useGame.setState((n) => ({ notice: n.notice && { ...n.notice, before } }));
    });
  });
  useGame.setState({ hostCheck: check });
}
