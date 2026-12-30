// The world market (#4202, core `market.rs`): what the screen asks before an order. Prices come from the engine
// (`crates/client/src/market.rs`), in hundredths of Gold, and hold if no other empire trades this turn.
import { isNoGoldPlayer } from './data';
import { dealsOn, freeGold, promisedResources } from './deals';
import { thousands } from './score';
import { freeStock } from './stockpile';
import type { MarketView, Order, OrderError, PlayerView, Resource, SupplyKind } from './types';
import { pendingSpend } from './ui/productionPurchases';
import { clientCall } from './wasmClient';

/** The most one order can name (core `validation::MAX_STORED`). */
export const MAX_TRADE = 1_000_000;

export interface TradeQuote {
  /** The Gold for all of it; null when nobody could pay it. */
  cost: number | null;
  price_after_buying: number;
  /** How many the limit buys, and for how much. */
  within_limit: number;
  within_cost: number;
  receipt: number;
  price_after_selling: number;
}
/** Null until the engine has loaded. */
export const tradeQuote = (row: MarketView, amount: number, limit = 0): TradeQuote | null =>
  clientCall<TradeQuote>({}, { m: 'market', ask: 'trade', kind: row.kind, q: row.q, amount, limit });

export type HandOrder = Extract<Order, { type: 'MarketBuy' | 'MarketSell' }>;
export const handOrder = (orders: readonly Order[], kind: SupplyKind): HandOrder | undefined =>
  orders.find((o): o is HandOrder => (o.type === 'MarketBuy' || o.type === 'MarketSell') && o.kind === kind);
export const withoutHandOrder = (orders: readonly Order[], kind: SupplyKind): Order[] =>
  orders.filter((o) => !((o.type === 'MarketBuy' || o.type === 'MarketSell') && o.kind === kind));
/** One order by hand per material: a new one replaces it. */
export const setHandOrder = (orders: readonly Order[], order: HandOrder): Order[] => [...withoutHandOrder(orders, order.kind), order];

/** The Gold a purchase of `kind` could spend, beside this turn's other orders. */
export const goldFor = (view: PlayerView, orders: readonly Order[], kind: SupplyKind): number =>
  Math.max(0, freeGold(view, withoutHandOrder(orders, kind)));

/** How much of `row` is left to sell by hand: free stock, less what this turn's other orders use or promise. */
export function sellable(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], row: MarketView): number {
  const free = (stock: PlayerView['stockpiles']) => { const s = stock?.find((x) => x.kind === row.kind); return s ? freeStock(s) : 0; };
  const used = free(view.stockpiles) - free([...pendingSpend(view, orders, errors).stock]);
  return Math.max(0, row.can_sell - used - promisedResources(view, withoutHandOrder(orders, row.kind), row.kind as Resource));
}

/** A new order's limit: a quarter over the price, for what other empires buy, and never more than you have. */
export const suggestedLimit = (cost: number | null, gold: number): number =>
  Math.min(gold, cost === null ? gold : Math.ceil((cost * 5) / 40) * 10);

/** The "sell everything above" rule in force, with this turn's change. */
export function sellAbove(row: MarketView, orders: readonly Order[]): number | null {
  const queued = orders.find((o) => o.type === 'SetSellAbove' && o.kind === row.kind);
  return queued?.type === 'SetSellAbove' ? queued.above : row.standing?.above ?? null;
}
/** Going back to the standing value drops the order. */
export function setSellAbove(orders: readonly Order[], row: MarketView, above: number | null): Order[] {
  const rest = orders.filter((o) => o.type !== 'SetSellAbove' || o.kind !== row.kind);
  return above === (row.standing?.above ?? null) ? rest : [...rest, { type: 'SetSellAbove', kind: row.kind, above }];
}

export interface StandingQuote { offered: number; sold: number; gold: number }
/** What the rule sells this turn after a sale of `byHand`; null until the engine has loaded. */
export function standingQuote(row: MarketView, free: number, byHand: number, above: number): StandingQuote | null {
  const offered = Math.max(0, free - byHand - above);
  const quote = clientCall<{ sold: number; gold: number }>({}, { m: 'market', ask: 'standing', kind: row.kind, q: row.q, by_hand: byHand, offered });
  return quote && { offered, ...quote };
}

/** A price in hundredths of Gold, as short as it stays useful: "0.64", "19.2", "1,240". */
export function priceText(hundredths: number): string {
  if (hundredths < 100) return (hundredths / 100).toFixed(2);
  if (hundredths < 9_995) return (hundredths / 100).toFixed(1);
  return thousands(Math.round(hundredths / 100));
}

/** Whether this player has a world market at all. */
export const hasMarket = (view: PlayerView): boolean => !!view.market?.length && !isNoGoldPlayer(view);

/** Whether the player can trade `kind` at the world market now. */
export const canTrade = (view: PlayerView, kind: SupplyKind): boolean => hasMarket(view) && view.market!.some((m) => m.kind === kind && !m.blocked);

/** The market's Gold for the same amount as an offer, to compare: what buying it costs and selling it pays. Null when you can't trade it there. */
export function marketPrice(view: PlayerView, kind: SupplyKind, amount: number): { buy: number | null; sell: number } | null {
  const row = canTrade(view, kind) && amount >= 1 ? view.market!.find((m) => m.kind === kind) : undefined;
  const quote = row && tradeQuote(row, Math.min(Math.trunc(amount), MAX_TRADE));
  return quote ? { buy: quote.cost, sell: quote.receipt } : null;
}

/** Where to buy `kind`, for advice: "at the world market", else "in a deal", or null. */
export const whereToBuy = (view: PlayerView, kind: SupplyKind): string | null =>
  canTrade(view, kind) ? 'at the world market' : dealsOn(view) ? 'in a deal' : null;
