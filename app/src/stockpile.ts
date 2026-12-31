// Stockpiles (#4200): materials pile up each turn, and each thing that needs one costs `COST` of it once. The rows
// come from `PlayerView.stockpiles` (core `stockpile.rs`); the core is authoritative.
import rules from './rules.generated.json' with { type: 'json' };
import type { Concession, Order, PeaceProposal, PlayerView, StockpileView, SupplyKind } from './types';

/** What one build, purchase, upgrade or Siege costs of each material it needs (core `stockpile::COST`). */
export const COST: number = rules.supply.cost;
/** What the works leave of each material they use (core `stockpile::KEPT`). */
export const KEPT: number = rules.supply.kept;

/** What is left once the builds in progress take theirs, before a Peace payment. */
export const looseStock = (s: Pick<StockpileView, 'held' | 'set_aside'>): number => s.held - (s.set_aside ?? 0);
/** What a Peace takes from stock this turn (core `stockpile::taken_from`). */
export const peaceReserve = (s: Pick<StockpileView, 'held' | 'set_aside' | 'peace_reserve'>): number =>
  Math.min(s.peace_reserve ?? 0, Math.max(0, looseStock(s)));
/** What can be spent now (core `StockpileView::free`). */
export const freeStock = (s: Pick<StockpileView, 'held' | 'set_aside' | 'peace_reserve'>): number => looseStock(s) - peaceReserve(s);

/** "10 Iron", "10 Microchips · 10 Munitions": a cost in materials, for `<Amounts>`. Null when nothing is needed. */
export const costText = (kinds: readonly SupplyKind[]): string | null =>
  kinds.length ? kinds.map((k) => `${COST} ${k}`).join(' · ') : null;

/** The core's refusal (`stockpile::shortage_text`), for a shortage that only this turn's orders cause. */
export function shortageText(s: StockpileView): string {
  const have = `Needs ${COST} ${s.kind}: you have ${s.set_aside || peaceReserve(s) ? `${Math.max(0, freeStock(s))} free` : s.held}. `;
  const income = s.income.total;
  if (income <= 0) return have + s.hint;
  const turns = Math.ceil((COST - freeStock(s)) / income);
  return `${have}+${income}\u00a0a\u00a0turn, ready in ${turns} ${turns === 1 ? 'turn' : 'turns'}.`;
}

/** The first of `kinds` the empire can't pay for, in words, or null. */
export function materialShortage(stock: readonly StockpileView[], kinds: readonly SupplyKind[]): string | null {
  const short = kinds.map((k) => stock.find((s) => s.kind === k)).find((s) => s && freeStock(s) < COST);
  return short ? shortageText(short) : null;
}

/**
 * Whether new works have an input: what comes in each turn, or what is free above the amount kept, is more than the other works
 * take (core `stockpile::has_input`).
 */
function hasInput(s: StockpileView): boolean {
  return Math.max(freeStock(s) - s.keep, s.comes_in ?? 0) > (s.works_take ?? 0);
}

/**
 * The first of `inputs` that a new Factory, Munitions Works or Chip Fab would lack, in the core's words
 * (`stockpile::input_text`), or null. `works_take` in `stock` counts every other works: standing, being built or bought.
 */
export function inputShortage(stock: readonly StockpileView[], inputs: readonly SupplyKind[]): string | null {
  const short = stock.find((s) => inputs.includes(s.kind) && !hasInput(s));
  if (!short) return null;
  const why = short.works_take
    ? `Needs more ${short.kind}: your other buildings take ${short.works_take} a turn.`
    : `Needs more than ${short.keep} ${short.kind}: you have ${Math.max(0, freeStock(short))} free.`;
  return short.keep === 0 ? `${why} ${short.hint}` : `${why} Your buildings only use ${short.kind} above ${short.keep}. ${short.hint}`;
}

/** The material a refusal is short of: "Needs 10 Steel: you have 4…", "Needs more than 10 Steel: you have 4…" and "Needs more Steel: your other buildings take 1…" give Steel. Null for any other refusal. */
export const shortKind = (reason: string): SupplyKind | null =>
  (/\bneeds (?:more than \d+|\d+|more) (\w+): you(?:r other buildings take| have)/i.exec(reason)?.[1] as SupplyKind | undefined) ?? null;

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
