// What a city's "Buy a tile" control says, shared by the old city panel (ui/CityBorders.tsx) and the phone shell's city
// page (mobile/pages/CityPage.tsx). No JSX: the button, its reason and the queued tile are worded here once.
import { bearing } from './empires';
import { itemName, TERRAIN_NAME } from './data';
import { distance, tileIndex } from './hex';
import { RESOURCE_INFO } from './resources';
import type { CityView, Hex, Order, OrderError, PlayerView } from './types';
import { tilePurchasePreview } from './ui/productionPurchases';

/** A refusal short enough to read at a glance. The full core wording stays on the button's title; an unmapped reason shows whole. */
export const tileBuyShortReason = (reason: string) => /already bought/.test(reason) ? 'Already bought this turn' : /resisting/.test(reason) ? 'Resisting occupation'
  : /^Occupied/.test(reason) ? 'Occupied' : /no free tile/.test(reason) ? 'No free tile in reach' : reason;

export interface TileBuyState {
  /** The tile queued for this turn, named as a player would ("Hills (Iron), 2 tiles NE"), with its price. */
  queued: { tile: Hex; what: string; price: number; goldBefore: number; error: string | null } | null;
  /** Why no tile can be bought now, short; null when the map can open. */
  reason: string | null;
  /** The core's own wording of a blocker, for a title or a slip. */
  blocker: string | null;
  /** The cheapest tile the city could buy, and the Gold it may spend. */
  cheapest: number | null;
  funds: number;
}

/** A tile as a player names it from the city: "Hills (Iron), 2 tiles NE". */
export function tileWhere(view: PlayerView, city: Pick<CityView, 'pos'>, at: Hex): string {
  const tile = view.tiles[tileIndex(at, view.width, view.height)];
  const n = distance(city.pos, at);
  return `${tile?.terrain ? TERRAIN_NAME[tile.terrain] : 'Tile'}${tile?.resource ? ` (${RESOURCE_INFO[tile.resource].name})` : ''}, ${n} tile${n === 1 ? '' : 's'} ${bearing(city.pos, at)}`;
}

export function tileBuyState(city: CityView, view: PlayerView, orders: Order[], errors: OrderError[]): TileBuyState {
  const buy = tilePurchasePreview(city, view, orders, errors);
  const queuedTag = buy.tags.find((t) => t.queued);
  let queued: TileBuyState['queued'] = null;
  if (buy.queued && queuedTag) {
    queued = { tile: buy.queued.tile, what: tileWhere(view, city, buy.queued.tile), price: queuedTag.price, goldBefore: buy.goldBefore, error: buy.error };
  }
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const otherName = buy.other?.type === 'BuyItem' ? itemName(buy.other.item, faction) : null;
  const reason = buy.blocker ? tileBuyShortReason(buy.blocker)
    : otherName ? `Cancel the ${otherName} purchase first`
    : !buy.tags.length ? 'No free tile in reach'
    : buy.tags.every((t) => !t.affordable) && buy.cheapest !== null ? `Need ${buy.cheapest - buy.funds} more Gold`
    : null;
  return { queued, reason, blocker: buy.blocker, cheapest: buy.cheapest, funds: buy.funds };
}
