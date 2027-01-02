// Price history, deltas, and recent trade pressure for the world market (#5361).
// All prices come from the engine (`MarketView` and `tradeQuote` at q = 0); nothing re-implements pricing rules.
import { MARKET_NEWS_TURNS, tradeQuote } from './market';
import { thousands } from './score';
import type { MarketNews, MarketView, PlayerId } from './types';

/** Turns counted as "recent" when summarising buyer and seller activity. */
export const RECENT_ACTIVITY_TURNS = 5;

/** Hundredths of Gold as the player reads them: "4.6", "12", "1,250". */
export const formatMarketPrice = (hundredths: number): string =>
  (hundredths < 10_000 ? String(Math.round(hundredths / 10) / 10) : thousands(Math.round(hundredths / 100)));

/** Signed change in hundredths of Gold: "+0.47", "−0.25", "−0.2", "+12". Never formats a non-zero change as "0". */
export function formatMarketDelta(hundredths: number): string {
  if (hundredths === 0) return '0';
  const sign = hundredths > 0 ? '+' : '−';
  const abs = Math.abs(hundredths);
  if (abs >= 10_000) return `${sign}${thousands(Math.round(abs / 100))}`;
  if (abs < 100) return `${sign}${Number((abs / 100).toFixed(2))}`;
  return `${sign}${Math.round(abs / 10) / 10}`;
}

/** Starting ("normal") buy price for one unit at q = 0, in hundredths of Gold. Null until WASM loads when q !== 0. */
export function baseBuyPrice(row: Pick<MarketView, 'kind' | 'q' | 'buy_price'>): number | null {
  if (row.q === 0) return row.buy_price;
  return tradeQuote({ kind: row.kind, q: 0 }, 1)?.price ?? null;
}

/** Percentage difference from the starting price (rounded integer), or null if base price is unavailable. */
export function vsBasePercent(buyPrice: number, baseBuy: number | null): number | null {
  if (!baseBuy || baseBuy <= 0) return null;
  return Math.round(((buyPrice - baseBuy) / baseBuy) * 100);
}

/** One resolved turn in the price chart. */
export interface PricePoint {
  turn: number;
  /** Buy price before this turn's trades, in hundredths of Gold. */
  from: number;
  /** Buy price after this turn's trades, in hundredths of Gold. */
  price: number;
  /** Total units bought on this turn. */
  bought: number;
  /** Total units sold on this turn (positive). */
  sold: number;
  /** Who traded what on this turn. */
  trades: readonly [PlayerId | null, number][];
}

/**
 * Exact turn-by-turn buy price and trade volume over the last `windowTurns` resolved turns
 * (up to `currentTurn - 1`, or `[currentTurn]` on turn 1), ordered oldest first.
 */
export function priceSeries(row: Pick<MarketView, 'buy_price' | 'news'>, currentTurn: number, windowTurns = MARKET_NEWS_TURNS): PricePoint[] {
  const endTurn = Math.max(1, currentTurn - 1);
  const startTurn = Math.max(1, endTurn - windowTurns + 1);
  const byTurn = new Map<number, MarketNews>();
  for (const n of row.news ?? []) byTurn.set(n.turn, n);

  const reversed: PricePoint[] = [];
  let afterPrice = row.buy_price;
  for (let t = endTurn; t >= startTurn; t--) {
    const entry = byTurn.get(t);
    if (entry) {
      let bought = 0, sold = 0;
      for (const [, amount] of entry.trades) {
        if (amount > 0) bought += amount;
        else if (amount < 0) sold += -amount;
      }
      reversed.push({ turn: t, from: entry.from, price: entry.to, bought, sold, trades: entry.trades });
      afterPrice = entry.from;
    } else {
      reversed.push({ turn: t, from: afterPrice, price: afterPrice, bought: 0, sold: 0, trades: [] });
    }
  }
  return reversed.reverse();
}

export interface MarketMetrics {
  /** Change in buy price on the immediately preceding turn (`currentTurn - 1`), in hundredths of Gold. */
  lastDelta: number;
  /** Percentage change on the immediately preceding turn, or 0 if no move. */
  lastPct: number;
  /** Net change across the last `RECENT_ACTIVITY_TURNS` resolved turns, in hundredths of Gold. */
  recentDelta: number;
  /** Net change across the visible 20-turn window, in hundredths of Gold. */
  windowDelta: number;
  /** Starting buy price at q = 0, in hundredths of Gold (null until WASM loads when q !== 0). */
  baseBuy: number | null;
  /** Percentage difference between current buy price and `baseBuy`, or null. */
  vsBasePct: number | null;
  /** Units bought and sold in the last `RECENT_ACTIVITY_TURNS` resolved turns. */
  recentBought: number;
  recentSold: number;
  /** Total units bought and sold across the whole visible window. */
  windowBought: number;
  windowSold: number;
  /** Direction for trend coloring: 1 = up/high, -1 = down/low, 0 = flat/normal. */
  direction: -1 | 0 | 1;
}

export function marketMetrics(row: Pick<MarketView, 'kind' | 'q' | 'buy_price' | 'news'>, currentTurn: number, series = priceSeries(row, currentTurn)): MarketMetrics {
  const last = row.news?.[0];
  const lastDelta = last && last.turn === currentTurn - 1 ? last.to - last.from : 0;
  const lastPct = lastDelta !== 0 && last!.from > 0 ? Math.round((lastDelta / last!.from) * 100) : 0;
  const baseBuy = baseBuyPrice(row);
  const vsBasePct = vsBasePercent(row.buy_price, baseBuy);

  const recentStart = Math.max(1, currentTurn - RECENT_ACTIVITY_TURNS);
  let recentBought = 0, recentSold = 0, windowBought = 0, windowSold = 0;
  let recentFirstFrom: number | null = null;
  for (const pt of series) {
    windowBought += pt.bought;
    windowSold += pt.sold;
    if (pt.turn >= recentStart) {
      if (recentFirstFrom === null) recentFirstFrom = pt.from;
      recentBought += pt.bought;
      recentSold += pt.sold;
    }
  }
  const recentDelta = recentFirstFrom !== null ? row.buy_price - recentFirstFrom : 0;
  const windowDelta = series.length ? row.buy_price - series[0]!.from : 0;

  // Color follows the most immediate real signal: last turn's move, else recent window move, else distance from starting price.
  const signal = lastDelta !== 0 ? lastDelta : recentDelta !== 0 ? recentDelta : windowDelta !== 0 ? windowDelta : (vsBasePct !== null && Math.abs(vsBasePct) >= 5 ? vsBasePct : 0);
  const direction: -1 | 0 | 1 = signal > 0 ? 1 : signal < 0 ? -1 : 0;

  return { lastDelta, lastPct, recentDelta, windowDelta, baseBuy, vsBasePct, recentBought, recentSold, windowBought, windowSold, direction };
}
