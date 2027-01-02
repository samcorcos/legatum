// Before-end-turn warning when an accepted melee order or standing march reaching a city this turn
// could cancel a Peace (`WAR_MOVED_ON` in core `limited_wars`). Kept outside `limitedWars.ts` so
// that file stays free of React/WASM imports.
import { attacksInMelee } from './data';
import { atWar } from './diplomacy';
import { hexEq } from './hex';
import { forecastOrders, reachesThisTurn } from './map/battlePreview';
import { celticSack } from './ui/forecastWarnings';
import type { Order, OrderError, PlayerView, TeamId } from './types';

const orList = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} or ${names[names.length - 1]}`);

/** One-line warning when a held, accepted melee order or standing march reaches a city whose capture cancels Peace with `enemy`. */
export function peaceCaptureWarning(
  view: PlayerView,
  enemy: TeamId,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): string | null {
  if (view.diplomacy?.legacy) return null;
  const plan = forecastOrders(view, orders, errors);
  const team = (p: number) => view.players.find((x) => x.id === p)?.team;
  const names = view.cities.filter((c) => {
    const legal = team(c.occupied_from ?? c.owner);
    return atWar(view, c.owner)
      && (legal === enemy || (legal === view.team && team(c.owner) === enemy))
      && !celticSack(view, c, view.me)
      && plan.some((o) => (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && hexEq(o.to, c.pos)
        && view.units.some((u) => u.id === o.unit && u.owner === view.me && u.military && attacksInMelee(u.kind))
        && reachesThisTurn(view, o.unit, c.pos, plan));
  }).map((c) => c.name);
  return names.length ? `If you take ${orList(names)} this turn, this Peace is cancelled.` : null;
}
