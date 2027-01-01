// Taking back a War declared this turn. Every Cancel for one uses this.
import { peacefulAt, warDeclaration } from './diplomacy';
import { nameIfMet } from './empires';
import { answerDecision } from './notice';
import { counted } from './plural';
import { withThe } from './resources';
import { useGame, type State } from './store';
import type { Hex, Order, OrderError, PlayerView, TeamId } from './types';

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

const text = (view: PlayerView, team: TeamId, also: number) =>
  `War on ${withThe(nameIfMet(view, team))} cancelled${also > 0 ? `, with ${counted(also, 'order')} that needed it` : ''}`;

/** Cancels it, confirmed over the map with Undo. */
export function cancelWar(team: TeamId): void {
  const { client, seat, views, orders } = useGame.getState(), view = views?.[seat], before = orders[seat] ?? [];
  if (!view || !client) return;
  const left = withoutWar(view, before, team, (list) => client.validate(view.me, list));
  if (answerDecision(text(view, team, before.length - left.length - 1), () => left) && client.kind === 'remote') useGame.setState({ warCancelled: view.turn });
}

const warsIn = (orders: Order[]) => orders.flatMap((o) => (o.type === 'DeclareWar' ? [o.against] : []));
const keys = (orders: Order[]) => new Set(orders.map((o) => JSON.stringify(o)));
/** Orders are compared by what they say: the host's lists are copies. */
const without = (orders: Order[], gone: Set<string>) => orders.filter((o) => !gone.has(JSON.stringify(o)));
const actor = (o: Order) => ('unit' in o ? o.unit : 'plane' in o ? o.plane : null);

/**
 * Online only the host's engine can say what else a cancelled War carried. It answers every list it is sent, in turn. So an
 * order it took in one list and refuses in the next, where a War has gone, needed that War. It goes too, with an Undo that
 * keeps later edits. Any other order the host refuses stays, for the player to fix. So does every one when an answer between
 * the two was lost (`next` is false): another edit may be why it is refused. Only the answer to the `latest` list lets Ready go.
 */
export function hostAnswered(list: Order[], errors: OrderError[], next: boolean, latest: boolean): void {
  const { views, seat, orders, hostVerdict: last } = useGame.getState(), view = views?.[seat], plan = orders[seat] ?? [];
  if (!view) return;
  const judged = list.filter((o) => o.type !== 'AirHeal'); // Resting Fighters come last, and are not in the player's list.
  const taken = judged.filter((_, i) => !refusedAt(errors, i)), refused = without(judged, keys(taken));
  useGame.setState({ hostVerdict: { turn: view.turn, orders: judged, taken } });
  const was = next && last?.turn === view.turn ? last : null;
  const over = was ? warsIn(was.orders).filter((t) => !warsIn(judged).includes(t) && !warsIn(plan).includes(t)) : [];
  const took = keys(was?.taken ?? []), needed = refused.filter((o) => took.has(JSON.stringify(o)));
  const left = over.length ? without(plan, keys(needed)) : plan;
  if (was && left.length < plan.length) {
    const kept = over.reduce((all, team) => withoutWar(view, all, team, () => []), was.orders);
    const gone = [...without(was.orders, keys(kept)), ...without(plan, keys(left))];
    answerDecision(text(view, over[0]!, gone.length - over.length), () => left);
    const busy = left.map(actor), back = gone.filter((o) => actor(o) === null || !busy.includes(actor(o)));
    const again = keys([...left, ...back]), before = [...was.orders.filter((o) => again.has(JSON.stringify(o))), ...without(left, keys(was.orders))];
    useGame.setState((n) => ({ notice: n.notice && { ...n.notice, before } }));
  } else if (latest && JSON.stringify(judged) === JSON.stringify(plan)) useGame.setState({ warCancelled: null });
}

/** Whether a War was cancelled this turn and the host has yet to check the orders without it. */
export const hostChecking = (s: State): boolean => s.client?.kind === 'remote' && s.warCancelled !== null && s.warCancelled === s.views?.[0]?.turn;

/** Waits for that check. False when it takes too long. */
export const hostChecked = (ms: number): Promise<boolean> => new Promise((done) => {
  const end = (answered: boolean) => { clearTimeout(timer); stop(); done(answered); };
  const timer = setTimeout(() => end(false), ms);
  const stop = useGame.subscribe((s) => { if (!hostChecking(s) || s.net?.conn !== 'open') end(true); });
});
