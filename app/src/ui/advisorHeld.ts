import { hexEq } from '../hex';
import { productionQueue } from '../orders';
import { itemKey } from '../data';
import type { AdvisorStep } from './advisorModel';
import type { CityId, Hex, Order, PlayerView } from '../types';

// An order the game refuses stays queued until it is cancelled, so its button already shows it as chosen. Advice to press
// that button again would change nothing, or switch the order off. Another choice in the same place is still good advice.

/** The queued orders the game refuses. `orders`: the accepted ones, taken from `held`. */
export const refusedAmong = (held: readonly Order[], orders: readonly Order[]): Order[] => held.filter((o) => !orders.includes(o));

/** Whether `city`'s list already has the build `key` first, by an order the game refuses. */
export function refusedBuild(refused: readonly Order[], city: CityId, key: string): boolean {
  const first = productionQueue(refused, city, null)[0];
  return !!first && itemKey(first) === key;
}

/** Whether a step asks for a build or a technology that is already chosen and refused. */
export function asksAgain(v: PlayerView, steps: readonly AdvisorStep[], refused: readonly Order[]): boolean {
  if (!refused.length) return false;
  const first = steps[0]?.target;
  const city = first?.kind === 'tile' ? v.cities.find((c) => c.owner === v.me && hexEq(c.pos, first.hex))?.id
    : first?.kind === 'control' && first.name === 'openCity' ? Number(first.value) : undefined;
  return steps.some(({ target }) => target?.kind === 'control' && target.value !== undefined
    && ((target.name === 'build' && city !== undefined && refusedBuild(refused, city, target.value))
      || (target.name === 'tech' && refused.some((o) => (o.type === 'SetResearch' && o.tech === target.value) || (o.type === 'SetResearchQueue' && o.techs.some((t) => t === target.value))))));
}

const aim = (o: Order): Hex | null => ('to' in o && typeof o.to === 'object' ? o.to : 'target' in o && typeof o.target === 'object' ? o.target : null);
/** The same order for the same unit: the same button, or the same tile. */
export function sameUnitOrder(a: Order, b: Order): boolean {
  const x = aim(a), y = aim(b), moves = (o: Order) => (o.type === 'MoveUnitPath' ? 'MoveUnit' : o.type);
  return moves(a) === moves(b) && 'unit' in a && 'unit' in b && a.unit === b.unit && (x && y ? hexEq(x, y) : x === y);
}
