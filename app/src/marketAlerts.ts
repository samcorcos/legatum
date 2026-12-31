// Your own purchases at the world market that this turn's Gold won't pay for in full: said in This Turn, the console and
// the End Turn check, each with a way to the order. No decision: the player may want it so.
import { feel } from './feel';
import { buyForecasts, isShort, shortAmount, type BuyForecast } from './market';
import { useGame } from './store';
import type { Order, OrderError, PlayerView, SupplyKind } from './types';

export const shortPurchases = (view: PlayerView, orders: readonly Order[], errors: readonly OrderError[] = []): BuyForecast[] =>
  view.finished ? [] : buyForecasts(view, orders, errors).filter(isShort);

/** "Buying about 40 of 100 Machines". */
export const shortPurchaseTitle = (f: BuyForecast): string => `Buying ${shortAmount(f)} ${f.order.kind}`;

/** Opens the market on that material, where the order can be changed. */
export const openMarket = (kind: SupplyKind) => {
  useGame.getState().set({ diplomacyOpen: true, diplomacyTab: 'market', marketDraft: { kind }, reportOpen: false, techOpen: false });
  feel.select();
};
