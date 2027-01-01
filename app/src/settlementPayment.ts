// The payment on the peace table (core `concessions`): Gold and one strategic resource, each a turn at a time or at once. Who
// can pay whom, the legal limits of each amount, and the draft's payment as the order carries it.
import { isNoGoldPlayer } from './data';
import { freeExportableResource, goldToOffer, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, promisedGpt, spareSupplyOf } from './deals';
import { CONCESSION_TURNS, ours } from './limitedWars';
import { STRATEGIC_RESOURCES } from './resources';
import { peacePaidBy, streamOf } from './stockpile';
import type { CityId, Concession, Order, PaymentLocks, PaymentView, PlayerId, PlayerView, Resource, WarFront } from './types';

/** Core `concessions::TURNS` and `diplomacy::PEACE_TRUCE_TURNS`. */
export const PAYMENT_TURNS = CONCESSION_TURNS, TRUCE_TURNS = 10;
/** Core `RATE_PER_CITY`, `GOLD_RATE_PER_CITY`, `IMPOSED_GOLD_PER_CITY`, `IMPOSED_GOLD_DIVISOR` and `IMPOSED_LUMP_PER_CITY`. */
const RATE_PER_CITY = 4, GOLD_RATE_PER_CITY = 5, IMPOSED_GOLD_PER_CITY = 100, IMPOSED_GOLD_DIVISOR = 2, IMPOSED_LUMP_PER_CITY = 40;

/** The payment as the player sees it. A lock is for "What else can I get in payment?", which changes only the open parts. */
export interface Payment { gold: number; /** The Gold is paid each turn. */ goldEach: boolean; resource: Resource | null; atOnce: boolean; amount: number; goldLock: boolean; resourceLock: boolean; /** Filled in by the game. */ goldAdded: boolean; resourceAdded: boolean }
export const NO_PAYMENT: Payment = { gold: 0, goldEach: false, resource: null, atOnce: false, amount: 0, goldLock: false, resourceLock: false, goldAdded: false, resourceAdded: false };

/** You ask for a payment, or you make one. */
export type PaySide = 'get' | 'pay';
export interface PayPair { payer: PlayerId; recipient: PlayerId }
export interface GoodLimit { /** Each turn, and at once. */ rate: number; once: number; /** What the payer makes a turn that both know of, less what it owes others and, for you, what this turn's other orders promise. */ makes: number; /** Both know this resource. */ known: boolean }
export interface PayLimits { returned: number; /** At once, and each turn. */ gold: number; goldRate: number; /** Your own Gold a turn free, before the limit for each city. */ goldFree: number; /** Why no Gold can change hands. */ noGold: 'you' | 'they' | null; goods: Record<string, GoodLimit> }

export const paymentOf = (c: Concession | null | undefined, locked = false): Payment => (!c ? NO_PAYMENT : {
  ...NO_PAYMENT, gold: c.gold_per_turn || c.gold || 0, goldEach: !!c.gold_per_turn, resource: c.resource?.resource ?? null, amount: c.resource?.amount ?? 0, atOnce: !!c.at_once,
  goldLock: locked && !!(c.gold || c.gold_per_turn), resourceLock: locked && !!c.resource,
});
/** The order's payment, or null when nothing is paid. */
export function concessionOf(p: Payment, pair: PayPair | null): Concession | null {
  const goods = p.resource && p.amount > 0 ? { resource: p.resource, amount: p.amount } : null;
  if (!pair || (p.gold <= 0 && !goods)) return null;
  return { payer: pair.payer, recipient: pair.recipient, ...(p.gold > 0 && (p.goldEach ? { gold_per_turn: p.gold } : { gold: p.gold })), ...(goods && { resource: goods }), ...(goods && p.atOnce && { at_once: true }) };
}
export function sameConcession(a: Concession | null | undefined, b: Concession | null | undefined): boolean {
  const text = (c: Concession | null | undefined) => (c ? [c.payer, c.recipient, c.gold ?? 0, c.gold_per_turn ?? 0, c.resource?.resource, c.resource?.amount, !!c.at_once].join() : '');
  return text(a) === text(b);
}
export const locksOf = (p: Payment): PaymentLocks => ({
  ...(p.goldLock && { gold: { amount: p.gold, ...(p.goldEach && { each_turn: true }) } }),
  ...(p.resourceLock && { resource: p.resource ? { term: { resource: p.resource, amount: p.amount, ...(p.atOnce && { at_once: true }) } } : 'none' }),
});
/** Only what the player locked. */
export const lockedPart = (p: Payment): Payment => ({ ...p, ...(!p.goldLock && { gold: 0 }), ...(!p.resourceLock && { resource: null, amount: 0 }) });

/** Cities of the payer's that the recipient hands back when `cities` change owner. */
const returnedBy = (front: WarFront, pair: PayPair, cities: readonly CityId[]) =>
  (front.cities ?? []).filter((c) => c.legal === pair.payer && c.holder === pair.recipient && !cities.includes(c.city)).length;

export const samePair = (a: PayPair | null | undefined, b: PayPair | null | undefined) => a?.payer === b?.payer && a?.recipient === b?.recipient;
/** Everyone who can pay whom for a city handed back on these terms, the most cities first: only you can pay for your side, and a
 *  teammate may be paid. With no city handed back, everyone who could be. */
export function payPairs(view: PlayerView, front: WarFront, side: PaySide | null, cities: readonly CityId[]): PayPair[] {
  const rows = (front.payments ?? []).filter((r) => side === 'pay' ? r.payer === view.me : side === 'get' && ours(view, r.recipient));
  const back = (r: PaymentView) => returnedBy(front, r, cities), some = rows.filter((r) => back(r) > 0);
  const rank = (r: PaymentView) => (r.recipient === view.me ? 500 : 0) + back(r);
  return (some.length ? some : rows).sort((a, b) => rank(b) - rank(a)).map(({ payer, recipient }) => ({ payer, recipient }));
}

/** The legal limits of each amount (core `concessions::check` and `imposed`). `orders` are yours without this one. */
export function payLimits(view: PlayerView, front: WarFront, pair: PayPair | null, cities: readonly CityId[], orders: Order[]): PayLimits {
  const row = pair && front.payments?.find((r) => r.payer === pair.payer && r.recipient === pair.recipient);
  if (!pair || !row) return { returned: 0, gold: 0, goldRate: 0, goldFree: 0, noGold: null, goods: {} };
  const returned = returnedBy(front, pair, cities), impose = !!front.impose, mine = pair.payer === view.me;
  const has = mine ? goldToOffer(view, orders, true) : view.players.find((p) => p.id === pair.payer)?.gold ?? 0;
  const bare = [pair.payer, pair.recipient].find((p) => isNoGoldPlayer(view, p));
  const owner = (id: CityId) => { const c = (front.cities ?? []).find((x) => x.city === id); return !c ? undefined : !cities.includes(id) ? c.legal : c.holder !== c.legal ? c.holder : view.me; };
  const goods = Object.fromEntries(STRATEGIC_RESOURCES.map((r): [Resource, GoodLimit] => {
    const known = [pair.payer, pair.recipient].every((p) => p === view.me || spareSupplyOf(view, p, r) !== undefined);
    const output = (row.elsewhere?.[r] ?? 0) + (row.cities ?? []).reduce((n, [id, each]) => n + (owner(id) === pair.payer ? each[r] ?? 0 : 0), 0);
    const queued = mine ? orders.reduce((n, o) => n + streamOf(peacePaidBy(view, o), r), 0) : 0;
    const makes = Math.max(0, output - (row.owed?.[r] ?? 0) - queued), stock = mine ? freeExportableResource(view, orders, r) : spareSupplyOf(view, pair.payer, r) ?? 0;
    return [r, !known || !returned ? { rate: 0, once: 0, makes, known } : { known, makes, rate: Math.min(MAX_DEAL_RESOURCE, RATE_PER_CITY * returned, makes),
      once: Math.min(MAX_DEAL_RESOURCE, stock, impose ? IMPOSED_LUMP_PER_CITY * returned : Infinity) }];
  }));
  // What another empire earns is its own business: only your own income limits what you offer.
  const income = mine ? Math.max(0, (row.gold_free ?? 0) - promisedGpt(view, orders)) : Infinity;
  return { returned, goods, goldFree: mine ? income : 0, goldRate: bare !== undefined ? 0 : Math.min(MAX_DEAL_GPT, GOLD_RATE_PER_CITY * returned, income), noGold: bare === undefined ? null : ours(view, bare) ? 'you' : 'they',
    gold: bare !== undefined || !returned ? 0 : Math.max(0, Math.min(MAX_DEAL_GOLD, impose ? Math.min(IMPOSED_GOLD_PER_CITY * returned, Math.floor(has / IMPOSED_GOLD_DIVISOR)) : has)) };
}
export const capOf = (l: PayLimits, resource: Resource | null, atOnce: boolean): number => (resource ? l.goods[resource]?.[atOnce ? 'once' : 'rate'] ?? 0 : 0);

export const goldCap = (l: PayLimits, each: boolean): number => (each ? l.goldRate : l.gold);

/** The payment within its limits: a city switched can lower them. A resource with nothing left to give goes. */
export function fitPayment(p: Payment, l: PayLimits): Payment {
  const gold = Math.min(p.gold, goldCap(l, p.goldEach)), amount = Math.min(p.amount, capOf(l, p.resource, p.atOnce));
  if (gold === p.gold && amount === p.amount) return p;
  return { ...p, gold, ...(p.gold > 0 && !gold && { goldLock: false, goldAdded: false }), ...(p.resource && (amount > 0 ? { amount } : { resource: null, amount: 0, resourceLock: false, resourceAdded: false })) };
}
/** Choosing a resource, or another way to pay it: the form it can be paid in, and an amount to start from. */
export function choose(p: Payment, l: PayLimits, resource: Resource, atOnce = p.atOnce): Payment {
  const form = capOf(l, resource, atOnce) > 0 ? atOnce : !atOnce, cap = capOf(l, resource, form);
  const amount = Math.min(cap, p.resource === resource ? p.amount : form ? 10 : 1);
  return { ...p, resource, atOnce: form, amount, resourceLock: true, resourceAdded: false };
}
/** Another way to pay the Gold: the usual amount to start from, unless none is asked for. */
export function chooseGold(p: Payment, l: PayLimits, goldEach: boolean): Payment {
  const gold = p.gold > 0 ? Math.min(goldCap(l, goldEach), goldEach ? GOLD_RATE_PER_CITY : 100) : 0;
  return { ...p, gold, goldEach, goldLock: gold > 0 || p.goldLock, goldAdded: false };
}
