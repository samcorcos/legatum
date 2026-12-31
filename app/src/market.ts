// The world market (#4202, core `market.rs`): what the screen asks before an order. Prices come from the engine
// (`crates/client/src/market.rs`), in hundredths of Gold, and hold if no other empire trades this turn.
import { isNoGoldPlayer, sameItem } from './data';
import { diplomaticCost } from './diplomacy';
import { dealsOn, freeGold, promisedGold, promisedResources } from './deals';
import { acceptedOrders, effectiveProduction, pendingRecursiveAi } from './orders';
import { thousands } from './score';
import { freeStock } from './stockpile';
import type { Breakdown, MarketView, Order, OrderError, PlayerView, Resource, StockpileView, SupplyKind, UnitKind } from './types';
import { allResearched } from './ui/eraResearch';
import { pendingSpend } from './ui/productionPurchases';
import { clientCall } from './wasmClient';

/** The most one order can name (core `validation::MAX_STORED`). */
export const MAX_TRADE = 1_000_000;
/** The highest limit an order can carry (core `MarketBuy::max_gold` is an i32): one figure more and the engine can't read any of the orders. */
export const MAX_LIMIT = 2_147_483_647;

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

/**
 * What this turn's sale by hand takes of `kind`, for the figures that say what is left. Never a limit on other orders:
 * the market sells last, so a build or a deal takes the stock first and the engine then refuses the sale.
 */
export function sellingNow(orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind): number {
  const at = orders.findIndex((o) => o.type === 'MarketSell' && o.kind === kind), order = orders[at];
  return order?.type === 'MarketSell' && !errors.some((e) => e.index === at) ? order.amount : 0;
}

/** The Gold this turn's market purchases may spend. Everything else is paid before them, so nothing but a new purchase counts it as gone. */
export const marketLimits = (orders: readonly Order[]): number => orders.reduce((n, o) => n + (o.type === 'MarketBuy' ? o.max_gold : 0), 0);

/** The Gold a new purchase of `kind` can use: not already spent, nor promised to another purchase. */
export const goldFor = (view: PlayerView, orders: readonly Order[], kind: SupplyKind): number =>
  Math.max(0, freeGold(view, withoutHandOrder(orders, kind)) - marketLimits(withoutHandOrder(orders, kind)));

export type BuyOrder = Extract<Order, { type: 'MarketBuy' }>;
export interface BuyForecast {
  order: BuyOrder;
  /** How many arrive if no other empire trades. */
  filled: number;
  /** The Gold for all of it; null when nobody could pay it. */
  cost: number | null;
  /** The price of one after buying `filled`, in hundredths of Gold. */
  priceAfter: number;
  /** The Gold left for it now, and once this turn's income and upkeep are in. */
  free: number;
  budget: number;
  /** What sets the most it can spend. */
  cause: 'limit' | 'upkeep' | 'gold';
}
export const isShort = (f: BuyForecast): boolean => f.filled < f.order.amount;

/** What units bought, finished or disbanded this turn add to its upkeep. The engine prices both armies. */
function newUpkeep(view: PlayerView, orders: readonly Order[]): number {
  const army = view.units.filter((u) => u.owner === view.me);
  const joining = view.cities.filter((c) => c.owner === view.me && c.detail).flatMap((c) => {
    const { options, producing, production_stall } = c.detail!;
    const next = production_stall ? null : effectiveProduction(orders, c.id, producing);
    const finishes = !!next && options.find((o) => sameItem(o.item, next))?.turns === 1;
    return [...(finishes ? [next] : []), ...orders.flatMap((o) => (o.type === 'BuyItem' && o.city === c.id ? [o.item] : []))];
  }).flatMap((item) => (item.kind === 'Unit' ? [item.unit] : []));
  const staying = army.filter((u) => !orders.some((o) => o.type === 'DisbandUnit' && o.unit === u.id));
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const upkeep = (units: readonly UnitKind[]) => clientCall<{ gold_per_turn: number }>({}, {
    m: 'market', ask: 'upkeep', faction, faction_rules_off: view.rule_experiments?.faction_rules_off ?? [], units,
  })?.gold_per_turn ?? 0;
  return upkeep([...staying.map((u) => u.kind), ...joining]) - upkeep(army.map((u) => u.kind));
}

/**
 * What this turn's orders do to its Gold income: a city changed to or from a project, and what Science becomes once every
 * technology is known. Researching Recursive AI again takes all of the Science from the turn it starts (core `recursive_ai`).
 */
function newIncome(view: PlayerView, orders: readonly Order[]): number {
  let gold = 0, science = view.economy.science_per_turn.total;
  const before = science;
  for (const c of view.cities.filter((x) => x.owner === view.me && x.detail)) {
    const { producing, options, yields, idle_yields } = c.detail!;
    const next = effectiveProduction(orders, c.id, producing);
    if (next === producing || (next && producing && sameItem(next, producing))) continue;
    const then = (next ? options.find((o) => sameItem(o.item, next))?.yields : idle_yields)?.total;
    if (!then) continue;
    gold += then.gold - yields.total.gold;
    science += then.science - yields.total.science;
  }
  const r = view.research;
  if (!allResearched(r) || r.again?.under_way) return gold;
  const now = r.science_conversion ?? 'Gold';
  const order = orders.findLast((o) => o.type === 'SetScienceConversion');
  const chosen = order?.type === 'SetScienceConversion' ? order.to : now;
  const becomes = (to: string, amount: number) => (to === 'Gold' ? Math.floor(amount / 2) : 0);
  return gold + (r.again && pendingRecursiveAi(orders) ? 0 : becomes(chosen, science)) - becomes(now, before);
}

/**
 * What each queued purchase buys, as core `market.rs::settle` pays for them: at the end of the turn, from the Gold left
 * after everything else the turn spends and after upkeep, one material after another in `view.market`'s order. An order
 * with too little Gold is cut short, never refused. Empty until the engine has loaded.
 */
export function buyForecasts(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[] = []): BuyForecast[] {
  const valid = orders.filter((_, i) => !errors.some((e) => e.index === i));
  if (!valid.some((o) => o.type === 'MarketBuy')) return [];
  // An offer pays nothing until the other side accepts it.
  const promised = promisedGold(view, valid.filter((o) => o.type !== 'ProposeTreaty' && o.type !== 'ProposeSettlement'));
  // Leaving an Alliance in its protected window costs Gold too.
  const breach = valid.reduce((n, o) => n + (o.type === 'DeclareWar' || o.type === 'BreakTreaty' ? diplomaticCost(view, o) ?? 0 : 0), 0);
  let left = view.economy.gold - pendingSpend(view, valid, []).entries.reduce((n, entry) => n + entry.gold, 0) - promised - breach;
  const net = view.economy.gold_per_turn.total + newIncome(view, valid) - newUpkeep(view, valid);
  const out: BuyForecast[] = [];
  for (const row of view.market ?? []) {
    const order = valid.find((o): o is BuyOrder => o.type === 'MarketBuy' && o.kind === row.kind);
    if (!order) continue;
    const free = Math.max(0, left), budget = Math.max(0, left + net);
    const quote = tradeQuote(row, order.amount, Math.min(order.max_gold, budget));
    if (!quote) return [];
    const filled = quote.within_limit;
    out.push({ order, filled, cost: quote.cost, free, budget,
      priceAfter: filled < order.amount ? tradeQuote(row, filled)?.price_after_buying ?? row.buy_price : quote.price_after_buying,
      cause: budget < order.max_gold ? (budget < free ? 'upkeep' : 'gold') : 'limit' });
    left -= quote.within_cost;
  }
  return out;
}

/** "about 55 of 100", or null when it gets all of it. */
export const shortAmount = (f: BuyForecast | undefined): string | null =>
  !f || !isShort(f) ? null : `${f.filled ? `about ${thousands(f.filled)}` : 'none'} of ${thousands(f.order.amount)}`;

/** What a short purchase gets, and why. */
export function shortReason(f: BuyForecast): string {
  const { amount, kind, max_gold } = f.order, n = thousands(amount);
  const why = f.cause === 'limit' ? `your limit is ${thousands(max_gold)} Gold`
    : f.cause === 'upkeep' ? `you will have about ${thousands(f.budget)} Gold after this turn’s upkeep`
      : `you will have about ${thousands(f.budget)} Gold to spend`;
  if (amount === 1) return `You will get no ${kind}. ${f.cost === null ? 'No empire has the Gold for it.' : `It costs about ${thousands(f.cost)} Gold, and ${why}.`}`;
  return `You will get ${f.filled ? `only about ${thousands(f.filled)}` : 'none'} of the ${n} ${kind}. ${f.cost === null ? 'No empire has the Gold for all of them.'
    : `${amount === 1 ? '1 costs' : `All ${n} cost`} about ${thousands(f.cost)} Gold, and ${why}.`}`;
}

/** Said at once when a new order leaves a queued purchase, itself unchanged, less Gold than it had; null when none does. */
export function shrunkPurchase(view: PlayerView, before: { orders: readonly Order[]; errors: readonly OrderError[] }, after: { orders: readonly Order[]; errors: readonly OrderError[] }): string | null {
  const had = buyForecasts(view, before.orders, before.errors);
  if (!had.length) return null;
  const cut = buyForecasts(view, after.orders, after.errors).filter((f) => isShort(f) && had.some((h) =>
    h.order.kind === f.order.kind && h.order.amount === f.order.amount && h.order.max_gold === f.order.max_gold && h.filled > f.filled));
  return cut.length ? cut.map((f) => `Your order for ${thousands(f.order.amount)} ${f.order.kind} will now get ${f.filled ? `only about ${thousands(f.filled)}` : 'none'}, because less Gold is left.`).join(' ') : null;
}

/** How much of `row` is left to sell by hand: free stock, less what this turn's other orders use or promise. `after`: the stockpile those orders leave. */
export function sellable(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], row: MarketView,
  after = pendingSpend(view, orders, errors).stock.find((s) => s.kind === row.kind)): number {
  const before = view.stockpiles?.find((s) => s.kind === row.kind);
  const used = (before ? freeStock(before) : 0) - (after ? freeStock(after) : 0);
  return Math.max(0, row.can_sell - used - promisedResources(view, withoutHandOrder(acceptedOrders(orders, errors), row.kind), row.kind as Resource));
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

/** What the rule sells this turn, from the `free` stock and beside any sale by hand; null when no rule is in force. Buying a material pauses its rule. */
function ruleSale(row: MarketView, orders: readonly Order[], free: () => number): StandingQuote | null {
  const above = row.blocked ? null : sellAbove(row, orders), hand = handOrder(orders, row.kind);
  return above === null || hand?.type === 'MarketBuy' ? null : standingQuote(row, free(), hand?.amount ?? 0, above);
}

/** What the market takes of a material this turn, by hand and by rule, if nobody else trades. `orders` are the accepted ones, and `after` the stockpile they leave. The works forecast and the chip's tip both read it. */
export function soldAtMarket(view: PlayerView, orders: readonly Order[], after: StockpileView): { byHand: number; byRule: number } {
  const row = hasMarket(view) && !view.finished ? view.market!.find((m) => m.kind === after.kind) : undefined;
  if (!row) return { byHand: 0, byRule: 0 };
  const hand = handOrder(orders, row.kind);
  return { byHand: hand?.type === 'MarketSell' ? hand.amount : 0, byRule: ruleSale(row, orders, () => sellable(view, orders, [], row, after))?.sold ?? 0 };
}

/**
 * The Gold breakdown the player reads: the engine's income, plus what each "sell everything above" rule should sell this
 * turn. Offers and purchases still count only the engine's figure (`gold_per_turn`): a sale can bring less if others sell too.
 */
export function goldLedger(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): Breakdown & { sales: number } {
  const { total, parts } = view.economy.gold_per_turn;
  const valid = acceptedOrders(orders, errors);
  const rows: Breakdown['parts'] = [];
  for (const row of hasMarket(view) && !view.finished ? view.market! : []) {
    const gold = ruleSale(row, valid, () => sellable(view, orders, errors, row))?.gold ?? 0;
    if (gold > 0) rows.push([`${row.kind} sales`, gold]);
  }
  const sales = rows.reduce((n, [, gold]) => n + gold, 0);
  return { total: total + sales, parts: [...parts, ...rows], sales };
}
export const SALES_NOTE = 'Sales may bring less if other empires sell too.';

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

/** How to get more of `kind`, for advice: "buy Iron at the world market", "buy Iron in a deal", or for the Inca, who use no Gold, "trade for Iron in a deal". Null when there is no way. */
export const howToGet = (view: PlayerView, kind: SupplyKind, name: string = kind): string | null =>
  canTrade(view, kind) ? `buy ${name} at the world market` : !dealsOn(view) ? null : `${isNoGoldPlayer(view) ? 'trade for' : 'buy'} ${name} in a deal`;
