// The world market (#4202, #4641, core `market.rs`): what the screen asks before an order. Prices come from the engine
// (`crates/client/src/market.rs`). They hold for the whole turn, whatever other empires trade.
import { isNoGoldPlayer, sameItem } from './data';
import { dealsOn, freeGold, promisedGold, promisedGpt, promisedResources } from './deals';
import { acceptedOrders, heldOrder, isProductionOrder, productionYields } from './orders';
import { thousands } from './score';
import { cityAfterOrders } from './tombForecast';
import rules from './rules.generated.json' with { type: 'json' };
import { freeStock, looseStock, peacePaidBy, pendingOutgoingResources } from './stockpile';
import type { Breakdown, BuyRule, Cost, GoldPlan, MarketView, Order, OrderError, PlayerView, Resource, StockForecast, StockpileView, StockPlan, SupplyKind } from './types';
import { goldAfterPurchases, pendingSpend, type PendingSpend } from './ui/productionPurchases';
import { clientCall } from './wasmClient';

/** The most of one material an empire buys or sells in a turn (core `market::MOST_A_TURN`). */
export const MOST_A_TURN: number = rules.supply.marketMost;
/** How many turns of trades the News lists (core `market::NEWS_TURNS`). */
export const MARKET_NEWS_TURNS: number = rules.supply.marketNewsTurns;
/** How many turns of upkeep and payments the "keep a stock" rule leaves in the treasury (core `market::RESERVE_TURNS`). */
export const RESERVE_TURNS: number = rules.supply.marketReserveTurns;
/** The most a standing sale can keep (core `validation::MAX_STORED`). */
export const MAX_KEPT = 1_000_000;

export interface TradeQuote {
  /** The Gold for all of it; null when nobody could pay it. */
  cost: number | null;
  receipt: number;
  /** The price of one unit now, in hundredths of Gold. */
  price: number;
}
/** Null until the engine has loaded. */
export const tradeQuote = (row: Pick<MarketView, 'kind' | 'q'>, amount: number): TradeQuote | null =>
  clientCall<TradeQuote>({}, { m: 'market', ask: 'trade', kind: row.kind, q: row.q, amount });

export type HandOrder = Extract<Order, { type: 'MarketBuy' | 'MarketSell' }>;
/** For `heldOrder`: an order by hand for `kind`. */
export const isHandOrder = (kind: SupplyKind) => (o: Order): o is HandOrder => (o.type === 'MarketBuy' || o.type === 'MarketSell') && o.kind === kind;
export const handOrder = (orders: readonly Order[], kind: SupplyKind): HandOrder | undefined => orders.find(isHandOrder(kind));
export const withoutHandOrder = (orders: readonly Order[], kind: SupplyKind): Order[] =>
  orders.filter((o) => !((o.type === 'MarketBuy' || o.type === 'MarketSell') && o.kind === kind));
/** One order by hand per material: a new one replaces it. */
export const setHandOrder = (orders: readonly Order[], order: HandOrder): Order[] => [...withoutHandOrder(orders, order.kind), order];

/** What this turn's sale by hand takes of `kind`, for the figures that say what is left. Never a limit on other orders: a build ordered this turn takes the stock first, and the engine then refuses the sale. */
export function sellingNow(orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind): number {
  const at = orders.findIndex((o) => o.type === 'MarketSell' && o.kind === kind), order = orders[at];
  return order?.type === 'MarketSell' && !errors.some((e) => e.index === at) ? order.amount : 0;
}

/** What offers keep of `kind`, sent and not answered or made this turn, and deals you accept this turn. Nothing stops a build from using it: the offer then lapses. */
export const offered = (view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind): number =>
  pendingOutgoingResources(view, kind) + promisedResources(view, withoutHandOrder(acceptedOrders(orders, errors), kind), kind);

/** Everything that keeps `kind` beside builds and purchases, each once: this turn's sale by hand and `offered`. */
export const promisedNow = (view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind): number =>
  sellingNow(orders, errors, kind) + offered(view, orders, errors, kind);

/** "Free", wherever the game says it: what you can still use of `kind` this turn, after its orders and what offers promise. `stock`: `pendingSpend`'s, where the caller has it. */
export function freeNow(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind, stock = pendingSpend(view, orders, errors).stock): number {
  const s = stock.find((x) => x.kind === kind);
  return s ? Math.max(0, freeStock(s) - promisedNow(view, orders, errors, kind)) : 0;
}

/** What a purchase costs now. Null until the engine has loaded, or when nobody could pay it. */
export function purchaseCost(view: Pick<PlayerView, 'market'>, kind: SupplyKind, amount: number): number | null {
  const row = view.market?.find((m) => m.kind === kind);
  return row ? tradeQuote(row, amount)?.cost ?? null : null;
}

/** The Gold a new purchase of `kind` can use: what this turn's other orders leave. */
export const goldFor = (view: PlayerView, orders: readonly Order[], kind: SupplyKind): number =>
  Math.max(0, freeGold(view, withoutHandOrder(orders, kind)));

/** How much of `row` is left to sell by hand: free stock, less what this turn's other orders use or promise. */
export function sellable(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], row: MarketView): number {
  const free = (stock: PlayerView['stockpiles']) => { const s = stock?.find((x) => x.kind === row.kind); return s ? freeStock(s) : 0; };
  const used = free(view.stockpiles) - free([...pendingSpend(view, orders, errors).stock]);
  return Math.max(0, row.can_sell - used - promisedResources(view, withoutHandOrder(acceptedOrders(orders, errors), row.kind), row.kind as Resource));
}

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

/** The "keep at least" rule in force, with this turn's change. */
export function buyRule(row: MarketView, orders: readonly Order[]): BuyRule | null {
  const queued = orders.find((o) => o.type === 'SetStandingBuy' && o.kind === row.kind);
  return queued?.type === 'SetStandingBuy' ? queued.rule : row.standing_buy ?? null;
}
export function setBuyRule(orders: readonly Order[], row: MarketView, rule: BuyRule | null): Order[] {
  const rest = orders.filter((o) => o.type !== 'SetStandingBuy' || o.kind !== row.kind), now = row.standing_buy ?? null;
  return rule?.keep === now?.keep && rule?.price === now?.price ? rest : [...rest, { type: 'SetStandingBuy', kind: row.kind, rule }];
}

/** What a standing sale really leaves: never less than the other rule keeps, which would only buy it back (core `market::kept`). Null without one. */
export function sellsAbove(row: MarketView, orders: readonly Order[]): number | null {
  const above = sellAbove(row, orders);
  return above === null ? null : Math.max(above, buyRule(row, orders)?.keep ?? 0);
}

export interface StandingQuote { offered: number; sold: number; gold: number }
/** What the rule sells this turn after a sale of `byHand`; null until the engine has loaded. */
export function standingQuote(row: MarketView, free: number, byHand: number, above: number): StandingQuote | null {
  const offered = Math.max(0, free - byHand - above);
  const quote = clientCall<{ sold: number; gold: number }>({}, { m: 'market', ask: 'standing', kind: row.kind, q: row.q, by_hand: byHand, offered });
  return quote && { offered, ...quote };
}

/** What the rule sells of a material this turn, beside any sale by hand; null when no rule is in force. Buying the material pauses its rule. */
export function ruleSale(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], row: MarketView): StandingQuote | null {
  const valid = acceptedOrders(orders, errors), above = row.blocked ? null : sellsAbove(row, valid), hand = handOrder(valid, row.kind);
  return above === null || hand?.type === 'MarketBuy' ? null : standingQuote(row, sellable(view, orders, errors, row), hand?.amount ?? 0, above);
}

/** Replace only cities whose active build changes. The engine recalculates the empire totals
 * before standing trades, including weariness and Science paid as Gold. */
function productionIncome(view: PlayerView, valid: Order[], builds?: PendingSpend['effectiveProducing']): Breakdown {
  const { gold_per_turn: current, gold_forecast: plan } = view.economy;
  if (!plan || !valid.length) return current;
  const changes: [number, [number, number]][] = [];
  for (const city of view.cities) {
    if (city.owner !== view.me || !city.detail) continue;
    const detail = cityAfterOrders(view, city, valid).detail!;
    // A takeover can stop a governor's project. A purchase only overrides that
    // forecast when it advances the queue to a different build.
    let yields = detail.yields;
    const ordered = valid.some(o => isProductionOrder(o, city.id));
    if (ordered || valid.some(o => o.type === 'BuyItem' && o.city === city.id)) {
      builds ??= pendingSpend(view, valid).effectiveProducing;
      const active = builds.get(city.id);
      if (active !== undefined && (ordered || !sameItem(active, city.detail.producing))) {
        yields = productionYields(detail, active).planned;
      }
    }
    const { gold, science } = yields.total;
    if (gold !== city.detail.yields.total.gold || science !== city.detail.yields.total.science) changes.push([city.id, [gold, science]]);
  }
  return changes.length ? clientCall<Breakdown>({}, { m: 'gold', plan, changes }) ?? current : current;
}

/** The engine's `GoldPlan` with this turn's orders written in (core `market::Pledge`). */
function goldPlan(view: PlayerView, valid: Order[], builds?: PendingSpend['effectiveProducing']): GoldPlan | null {
  const plan = view.stock_plan?.gold;
  if (!plan) return null;
  const cities = promisedGold(view, valid.filter((o) => o.type === 'BuyCity'));
  const promised = { gold: plan.promised.gold + promisedGold(view, valid) - cities, a_turn: plan.promised.a_turn + promisedGpt(view, valid) };
  for (const o of valid) {
    if (o.type === 'RespondToProposal') promised.a_turn += peacePaidBy(view, o)?.gold_per_turn ?? 0;
    const offer = o.type === 'WithdrawProposal' ? view.diplomacy.proposals.find((x) => x.id === o.proposal && x.proposer === view.me) : undefined;
    if (!offer) continue;
    const peace = peacePaidBy(view, offer);
    promised.gold -= Math.max(0, offer.gold ?? 0) + (peace?.gold ?? 0);
    promised.a_turn -= Math.max(0, offer.gold_per_turn ?? 0) + (peace?.gold_per_turn ?? 0);
  }
  return { ...plan, income: builds ? productionIncome(view, valid, builds).total : plan.income, start: goldAfterPurchases(view, valid) - cities, promised };
}

export interface RulePurchase { missing: number; bought: number; gold: number; /** The Gold it could spend. */ spare: number; /** Why `spare` is 0: the Gold needed for upkeep, or an offer that interest may have to pay for (core `GoldPlan::spare`). */ reserve: number | null; interest: boolean; /** The Gold for a single unit. */ one: number | null }
/** What the "keep at least" rules buy this turn, in the order they are served. A rule rests in a turn you trade its material by hand. */
export function rulePurchases(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): Map<SupplyKind, RulePurchase> {
  const valid = acceptedOrders(orders, errors), out = new Map<SupplyKind, RulePurchase>();
  const rules = (view.market ?? []).flatMap((row) => { const rule = row.blocked || handOrder(valid, row.kind) ? null : buyRule(row, valid); return rule ? [{ row, rule }] : []; });
  const plan = rules.length ? goldPlan(view, valid) : null;
  const interest = !!plan?.interest && plan.promised.a_turn > 0, reserve = plan && plan.start <= plan.reserve ? plan.reserve : null;
  let spare = plan && !interest ? Math.max(0, plan.start - plan.promised.gold - RESERVE_TURNS * plan.promised.a_turn - plan.reserve) : 0;
  const stock = rules.length ? pendingSpend(view, orders, errors).stock : [];
  for (const { row, rule } of rules) {
    const held = stock.find((x) => x.kind === row.kind)?.held ?? 0;
    const missing = Math.max(0, Math.min(rule.keep - sellable(view, orders, errors, row), MAX_KEPT - held));
    const quote = clientCall<Pick<RulePurchase, 'bought' | 'gold' | 'one'>>({}, { m: 'market', ask: 'standing_buy', kind: row.kind, q: row.q, missing, price: rule.price, gold: spare });
    if (!quote) continue;
    out.set(row.kind, { missing, ...quote, spare, reserve, interest });
    spare -= quote.gold;
  }
  return out;
}

/**
 * `stock`, the stockpiles this turn's orders leave, each with what this turn and the next ones then bring. The engine
 * works it out from the view's own plan with the orders written in (core `stockpile::StockPlan::forecast`).
 * `next`: what the next queued builds cost. `cities`: those whose works can run.
 */
export function stockForecast(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], stock: StockpileView[], next: readonly Cost[], cities: StockPlan['cities'], builds: PendingSpend['effectiveProducing']): StockpileView[] {
  const plan = view.stock_plan;
  if (!plan) return stock;
  const valid = acceptedOrders(orders, errors);
  const each = (amount: (s: StockpileView) => number) => Object.fromEntries(stock.map((s) => [s.kind, amount(s)]));
  const saved = each((s) => next.reduce((n, c) => n + (c.kind === s.kind ? c.amount : 0), 0));
  const bought = (kind: SupplyKind) => { const o = handOrder(valid, kind); return o?.type === 'MarketBuy' ? o.amount : 0; };
  const trades = (view.market ?? []).flatMap((row): StockPlan['trades'] => {
    const above = row.blocked ? null : sellAbove(row, valid), buy = row.blocked ? null : buyRule(row, valid), by_hand = sellingNow(orders, errors, row.kind);
    if (above === null && !buy && !by_hand) return [];
    const own = view.stockpiles?.find((s) => s.kind === row.kind);
    const promised = Math.max(0, (own ? freeStock(own) : 0) - row.can_sell) + promisedResources(view, withoutHandOrder(valid, row.kind), row.kind);
    return [{ kind: row.kind, q: row.q, by_hand, above, buy, promised }];
  });
  const after = clientCall<Record<SupplyKind, StockForecast>>({}, { m: 'stock', plan: { ...plan, loose: each(looseStock), saved, arriving: each((s) => bought(s.kind)), cities, trades, gold: goldPlan(view, valid, builds) } });
  if (!after) return stock;
  return stock.map((s) => {
    const { income, coming, used, saved, works, hint } = after[s.kind];
    return { ...s, income, coming, used, saved, works: works ?? undefined, hint: hint ?? s.hint };
  });
}

/**
 * The Gold breakdown the player reads: the engine's income, plus what the standing rules sell and buy this turn.
 * Offers still use the starting income. Later turns forecast their own standing trades.
 */
export function goldLedger(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): Breakdown & { sales: number; purchases: number } {
  const { total, parts } = productionIncome(view, acceptedOrders(orders, errors));
  const rows: Breakdown['parts'] = [];
  for (const row of hasMarket(view) && !view.finished ? view.market! : []) {
    const gold = ruleSale(view, orders, errors, row)?.gold ?? 0;
    if (gold > 0) rows.push([`${row.kind} sales`, gold]);
  }
  const sales = rows.reduce((n, [, gold]) => n + gold, 0);
  const bought = hasMarket(view) && !view.finished ? [...rulePurchases(view, orders, errors)].filter(([, p]) => p.gold > 0) : [];
  const purchases = bought.reduce((n, [, p]) => n + p.gold, 0);
  return { total: total + sales - purchases, parts: [...parts, ...rows, ...bought.map(([kind, p]): [string, number] => [`${kind} purchases`, -p.gold])], sales, purchases };
}

/** Whether this player has a world market at all. */
export const hasMarket = (view: PlayerView): boolean => !!view.market?.length && !isNoGoldPlayer(view);

/** Whether the player can trade `kind` at the world market now. */
export const canTrade = (view: PlayerView, kind: SupplyKind): boolean => hasMarket(view) && view.market!.some((m) => m.kind === kind && !m.blocked);

/** The market's Gold for the same amount as an offer, to compare: what buying it costs and selling it pays. Null when you can't trade that much there in one turn. */
export function marketPrice(view: PlayerView, kind: SupplyKind, amount: number): { buy: number | null; sell: number } | null {
  const row = canTrade(view, kind) && amount >= 1 && amount <= MOST_A_TURN ? view.market!.find((m) => m.kind === kind) : undefined;
  const quote = row && tradeQuote(row, Math.trunc(amount));
  return quote ? { buy: quote.cost, sell: quote.receipt } : null;
}

/** How to get more of `kind`, for advice: "buy Iron at the world market", "buy Iron in a deal", or for the Inca, who use no Gold, "trade for Iron in a deal". Null when there is no way. */
export const howToGet = (view: PlayerView, kind: SupplyKind, name: string = kind): string | null =>
  canTrade(view, kind) ? `buy ${name} at the world market` : !dealsOn(view) ? null : `${isNoGoldPlayer(view) ? 'trade for' : 'buy'} ${name} in a deal`;

/** This turn's changes to a material's rules that were refused, and what each asked for in words: of its own row, or with the material's `name`. */
export function refusedRules(orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind, name = false): { order: Order; refused: string; text: string }[] {
  const of = name ? ` ${kind}` : '';
  return (['SetStandingBuy', 'SetSellAbove'] as const).flatMap((type) => {
    const held = heldOrder(orders, errors, (o) => o.type === type && o.kind === kind), o = held?.order;
    if (!held?.refused || !o) return [];
    const text = o.type === 'SetStandingBuy' ? o.rule ? `Can’t keep at least ${thousands(o.rule.keep)}${of}` : `Can’t stop keeping ${name ? kind : 'a stock'}`
      : o.type === 'SetSellAbove' ? o.above !== null ? `Can’t sell${of} above ${thousands(o.above)}` : `Can’t stop selling ${name ? kind : 'extra'}` : '';
    return [{ order: o, refused: held.refused, text }];
  });
}
