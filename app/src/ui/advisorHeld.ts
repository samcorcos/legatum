import { hexEq } from '../hex';
import { pendingResearchQueue, productionQueue } from '../orders';
import { sameItem } from '../data';
import type { CityId, CityView, Hex, Order, PlayerView, ProductionItem, TechId } from '../types';

// An order the game refuses stays queued until it is cancelled, so its button already shows it as chosen. Advice to press
// that button again would change nothing, or switch the order off. Another choice in the same place is still good advice.

/** The queued orders the game refuses. `orders`: the accepted ones, taken from `held`. */
export const refusedAmong = (held: readonly Order[], orders: readonly Order[]): Order[] => held.filter((o) => !orders.includes(o));

/** The build `city`'s list shows first, by an order the game refuses. A later item may be the cause, but Build on the first one still changes nothing. */
export const refusedBuild = (refused: readonly Order[], city: CityId): ProductionItem | undefined => productionQueue(refused, city, null)[0];

/** The view without those builds to choose, so a search for advice goes on to the next one. */
export const withoutRefusedBuilds = (v: PlayerView, refused: readonly Order[]): PlayerView => (!refused.length ? v : { ...v, cities: v.cities.map((c): CityView => {
  const build = refusedBuild(refused, c.id);
  return build && c.detail ? { ...c, detail: { ...c.detail, options: c.detail.options.filter((o) => !sameItem(o.item, build)) } } : c;
}) });

/** The technologies the research queue shows by an order the game refuses. */
export const refusedTechs = (refused: readonly Order[]): TechId[] => pendingResearchQueue([...refused]) ?? [];

const aim = (o: Order): Hex | null => ('to' in o && typeof o.to === 'object' ? o.to : 'target' in o && typeof o.target === 'object' ? o.target : null);
/** The same order for the same unit: the same button, or the same tile. */
export function sameUnitOrder(a: Order, b: Order): boolean {
  const x = aim(a), y = aim(b), moves = (o: Order) => (o.type === 'MoveUnitPath' ? 'MoveUnit' : o.type);
  return moves(a) === moves(b) && 'unit' in a && 'unit' in b && a.unit === b.unit && (x && y ? hexEq(x, y) : x === y);
}
