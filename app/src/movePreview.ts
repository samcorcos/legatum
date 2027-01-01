import { queuedWarTeams, queueDiplomacy, withQueuedWars } from './diplomacy';
import { distance, hexEq } from './hex';
import { setUnitOrder } from './orders';
import { planTurns, previewRoute, suresToClear } from './path';
import { perkMovementBonus } from './promotion';
import { useGame } from './store';
import type { DiplomaticAction, Hex, Order, PlayerView, TeamId, UnitView } from './types';

/** The unit's moves this turn: its full moves plus a movement perk queued this turn, which core applies before movement. */
export function turnMaxMoves(unit: UnitView, orders: readonly Order[]): number {
  const promote = orders.find(
    (o): o is Extract<Order, { type: 'PromoteUnit' }> =>
      o.type === 'PromoteUnit' && o.unit === unit.id && !!unit.promotion_choices?.includes(o.perk),
  );
  return unit.max_moves + (promote ? perkMovementBonus(promote.perk) : 0);
}

/** The route planner's "sure to clear its tile" test, from this client's attack forecast (issue 892). */
export function routeClears(view: PlayerView, pendingWars: readonly TeamId[] = []) {
  const client = useGame.getState().client;
  // `pendingWars`: this turn's surprise wars (`queuedWarTeams`, #2099), so a sure kill on their units clears the way too.
  return client ? suresToClear(view, (unit, at) => pendingWars.length > 0
    ? client.forecast(view.me, unit, at, 'Melee', undefined, [...pendingWars])
    : client.forecast(view.me, unit, at, 'Melee')) : undefined;
}

/** The route shown on the map. A unit can pass through a friend but cannot end its turn there. */
export function plannedRoute(view: PlayerView, unit: UnitView, to: Hex, orders: Order[], wars: readonly TeamId[], exact?: Hex[]) {
  const { path, risk, danger, crossed } = previewRoute(view, unit.pos, to, orders, unit.id, { avoidEnemyReach: true, clears: routeClears(view, wars), exact });
  const steps = path && planTurns(view, path, unit.pos, turnMaxMoves(unit, orders), (h) => !!crossed?.some((c) => hexEq(c, h)), unit);
  return { steps, risk, danger };
}

/** Turns from the start of War. Only an adjacent attack is certain when War starts next turn. */
export function declarationArrival(view: PlayerView, unit: UnitView, to: Hex, war: DiplomaticAction, orders: Order[]): number | null {
  if (distance(unit.pos, to) === 1) return 1;
  if (war.effective_turn !== view.turn) return null;
  // Replace any earlier route and open the borders of the target and its defenders before planning.
  const plan = setUnitOrder(queueDiplomacy(orders, war.order, view), { type: 'MoveUnit', unit: unit.id, to });
  const wars = queuedWarTeams(view, plan);
  return plannedRoute(withQueuedWars(view, wars), unit, to, plan, wars).steps?.at(-1)?.turn ?? null;
}
