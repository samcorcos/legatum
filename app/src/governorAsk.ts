// A governor asks before it builds a Forge, because a Forge costs Iron. The question is a stop in the turn's queue of
// decisions (`turnFlow.ts`) and is answered on the city's build list (`ui/CityPanel.tsx`). No JSX, no store.
import { sameItem } from './data';
import { FORGE, forgeAnswer, movesThisTurn } from './provinces';
import type { CityId, CityView, Order, OrderError, PlayerView, ProductionOption } from './types';
import { liveResourceBlocker, pendingSpend } from './ui/productionPurchases';

/** Per player: the cities whose question the player has been shown. A governor asks once, so it holds the turn once. */
export type AskedForges = Record<number, CityId[]>;

/** The cities asking for a Forge that could start one now, once this turn's other orders have taken their materials. A city you take over this turn has no governor to ask. */
export function forgeAsks(view: PlayerView, orders: Order[], errors: OrderError[] = []): { city: CityView; option: ProductionOption }[] {
  if (!view.provinces || view.finished) return [];
  const asking = view.cities.filter((c) => c.owner === view.me && c.detail?.asks_forge && forgeAnswer(c, orders) === null && !movesThisTurn(orders, 'RunByHand', c.id));
  if (!asking.length) return [];
  const spend = pendingSpend(view, orders, errors);
  return asking.flatMap((city) => {
    const option = city.detail!.options.find((o) => sameItem(o.item, FORGE));
    return option && !liveResourceBlocker(view, city, option, spend) ? [{ city, option }] : [];
  });
}

/** The asking cities whose question the player has not been shown yet. */
export const newForgeAsks = (view: PlayerView, orders: Order[], errors: OrderError[] = [], asked?: AskedForges): CityView[] =>
  forgeAsks(view, orders, errors).map((a) => a.city).filter((c) => !asked?.[view.me]?.includes(c.id));

/** The open city's unanswered question. */
export const openForgeAsk = (view: PlayerView, orders: Order[], errors: OrderError[] | undefined, selection: { kind: string; id?: number } | null | undefined): CityView | null =>
  selection?.kind === 'city' ? forgeAsks(view, orders, errors).find((a) => a.city.id === selection.id)?.city ?? null : null;
