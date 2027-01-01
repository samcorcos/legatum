// Stockpiles (#4200): materials pile up each turn, and each thing that needs one costs an amount of it once
// (core `industry::item_costs`). The rows come from `PlayerView.stockpiles` (core `stockpile.rs`); the core is authoritative.
import rules from './rules.generated.json' with { type: 'json' };
import type { Concession, Cost, Order, PeaceProposal, PlayerView, StockpileView, SupplyKind } from './types';

/** What Siege and early units cost (core `industry::SMALL_COST`). */
export const SMALL_COST: number = rules.supply.cost;

/** What is left once the builds in progress take theirs, before a Peace payment. */
export const looseStock = (s: Pick<StockpileView, 'held' | 'set_aside'>): number => s.held - (s.set_aside ?? 0);
/** What a Peace takes from stock this turn (core `stockpile::taken_from`). */
export const peaceReserve = (s: Pick<StockpileView, 'held' | 'set_aside' | 'peace_reserve'>): number =>
  Math.min(s.peace_reserve ?? 0, Math.max(0, looseStock(s)));
/** What can be spent now (core `StockpileView::free`). */
export const freeStock = (s: Pick<StockpileView, 'held' | 'set_aside' | 'peace_reserve'>): number => looseStock(s) - peaceReserve(s);

export const amountOf = (costs: readonly Cost[], kind: SupplyKind): number => costs.find((c) => c.kind === kind)?.amount ?? 0;

/** "50 Iron", "30 Microchips · 30 Munitions": a cost in materials, for `<Amounts>`. Null when nothing is needed. */
export const costText = (costs: readonly Cost[]): string | null =>
  costs.length ? costs.map((c) => `${c.amount} ${c.kind}`).join(' · ') : null;

/** The turns until `amount` has come in, or null when that is further off than the outlook (core `stockpile::turns_to`). */
export function turnsUntil(s: Pick<StockpileView, 'coming'>, amount: number): number | null {
  if (amount <= 0) return 0;
  const at = s.coming.findIndex((n) => n >= amount);
  return at < 0 ? null : at + 1;
}

/** The core's refusal (`stockpile::shortage_text`), for a shortage that only this turn's orders cause. `after`: what took the rest, where that is known. */
export function shortageText(s: StockpileView, amount: number, after = s.promised ? 'your queued orders' : null): string {
  const free = Math.max(0, freeStock(s));
  const have = `Needs ${amount} ${s.kind}: you have ${after ? `${free} left after ${after}` : s.set_aside || peaceReserve(s) ? `${free} free` : s.held}. `;
  const income = s.coming[0] ?? 0;
  // A purchase comes once: only what the next turn brings again is "a turn".
  const steady = income > 0 && s.coming[1] === 2 * income;
  const turns = turnsUntil(s, amount - freeStock(s));
  if (turns === null) return have + ((s.coming.at(-1) ?? 0) > 0 ? `You won't have enough within ${s.coming.length} turns.` : s.hint);
  const ready = `eady in ${turns} ${turns === 1 ? 'turn' : 'turns'}.`;
  return steady ? `${have}+${income}\u00a0a\u00a0turn, r${ready}` : `${have}R${ready}`;
}

/** The first of `costs` the empire can't pay, in words, or null. */
export function materialShortage(stock: readonly StockpileView[], costs: readonly Cost[]): string | null {
  for (const { kind, amount } of costs) {
    const s = stock.find((row) => row.kind === kind);
    if (s && freeStock(s) < amount) return shortageText(s, amount);
  }
  return null;
}

/**
 * The same sentence where the city may still use what a sale or an offer keeps, but "Free" has taken that off: it says how much of
 * what you have is promised. `promised`: `promisedNow` for a material. The figure after "you have" stays what the build can use.
 */
export const sayPromised = (reason: string, promised: (kind: SupplyKind) => number): string =>
  reason.replace(/(\bneeds \d+ (\w+): you have (\d+))(?: free)?(?=\.)/i, (said: string, start: string, kind: SupplyKind, has: string) => {
    const kept = Math.min(Number(has), promised(kind));
    return kept <= 0 ? said : kept === Number(has) ? `${start}, all of it in your sales and offers` : `${start}, but ${kept} of it is in your sales and offers`;
  });

/** How much is missing in the same sentence: 8 in "Needs 20 Iron: you have 12". */
export const shortAmount = (reason: string): number => {
  const m = /\bneeds (\d+) \w+: you have (\d+)/i.exec(reason);
  return m ? Math.max(0, Number(m[1]) - Number(m[2])) : 0;
};
/** The whole need in it: 20. */
export const needAmount = (reason: string): number => Number(/\bneeds (\d+) \w+: you have/i.exec(reason)?.[1] ?? 0);
/** The material a refusal is short of: "Needs 50 Steel: you have 4…" gives Steel. Null for any other refusal. */
export const shortKind = (reason: string): SupplyKind | null =>
  (/\bneeds \d+ (\w+): you have/i.exec(reason)?.[1] as SupplyKind | undefined) ?? null;

/** What an offer of ours or an order pays the other side for our cities in a Peace (#4506). */
export function peacePaidBy(view: Pick<PlayerView, 'diplomacy'> & Partial<Pick<PlayerView, 'me'>>, o: Order | PeaceProposal): Concession | null {
  const ours = (c: Concession | null | undefined) => (c && c.payer === view.me ? c : null);
  if (!('type' in o)) return ours(o.settlement?.concession);
  if (o.type === 'ProposeSettlement') return ours(o.concession);
  if (o.type !== 'RespondToProposal' || !o.accept) return null;
  return ours(view.diplomacy?.proposals?.find((p) => p.id === o.proposal)?.settlement?.concession);
}

/** The part of it that leaves the stock at once; a payment each turn has its own reserve (`peace_reserve`). */
export const lumpOf = (c: Concession | null, resource: SupplyKind): number => (c?.at_once && c.resource?.resource === resource ? c.resource.amount : 0);

/** The part of it that is paid every turn. */
export const streamOf = (c: Concession | null, resource: SupplyKind): number => (c && !c.at_once && c.resource?.resource === resource ? c.resource.amount : 0);

/** How much `resource` the viewer's open offers already pledge (core `available_resource_for_new_deal`). */
export function pendingOutgoingResources(view: Pick<PlayerView, 'me' | 'diplomacy'>, resource: SupplyKind): number {
  return (view.diplomacy?.proposals ?? []).reduce((n, p) => p.proposer !== view.me ? n
    : n + Math.max(0, p.resources?.find((t) => t.resource === resource)?.amount ?? 0) + lumpOf(peacePaidBy(view, p), resource), 0);
}

/**
 * A refusal the view gave at the start of the turn, as `stock` leaves it now. One that isn't about a material stands. One that is
 * stands word for word until an order changes what is free or comes in, then tells the new amounts; null once `costs` are covered.
 */
export function shortageNow(said: string, view: Pick<PlayerView, 'stockpiles'>, stock: readonly StockpileView[], costs: readonly Cost[]): string | null {
  const kind = shortKind(said), row = (rows: readonly StockpileView[]) => rows.find((s) => s.kind === kind);
  const before = row(view.stockpiles ?? []), now = row(stock);
  if (!before || !now || (freeStock(before) === freeStock(now) && now.coming.every((n, i) => n === before.coming[i]))) return said;
  const live = materialShortage(stock, costs);
  // "Siege: needs 10 Iron…" keeps what stands before it.
  return live && said.replace(/\bneeds \d+ .*$/is, (m) => m[0] + live.slice(1));
}
