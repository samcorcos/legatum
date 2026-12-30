// Stockpiles (#4200): materials pile up each turn, and each thing that needs one costs `COST` of it once. The rows
// come from `PlayerView.stockpiles` (core `stockpile.rs`); the core is authoritative.
import rules from './rules.generated.json' with { type: 'json' };
import type { StockpileView, SupplyKind } from './types';

/** What one build, purchase, upgrade or Siege costs of each material it needs (core `stockpile::COST`). */
export const COST: number = rules.supply.cost;
/** What the works leave of each material they use (core `stockpile::KEPT`). */
export const KEPT: number = rules.supply.kept;

/** What is left once the builds in progress take theirs. */
export const freeStock = (s: Pick<StockpileView, 'held' | 'set_aside'>): number => s.held - (s.set_aside ?? 0);

/** "10 Iron", "10 Microchips · 10 Munitions": a cost in materials, for `<Amounts>`. Null when nothing is needed. */
export const costText = (kinds: readonly SupplyKind[]): string | null =>
  kinds.length ? kinds.map((k) => `${COST} ${k}`).join(' · ') : null;

/** The core's refusal (`stockpile::shortage_text`), for a shortage that only this turn's orders cause. */
export function shortageText(s: StockpileView): string {
  const aside = s.set_aside ?? 0;
  const have = `Needs ${COST} ${s.kind}: you have ${s.held}${aside > 0 ? `, with ${aside} set aside for builds in progress` : ''}. `;
  const income = s.income.total;
  if (income <= 0) return have + s.hint;
  const turns = Math.ceil((COST - freeStock(s)) / income);
  return `${have}+${income} a turn, ready in ${turns} ${turns === 1 ? 'turn' : 'turns'}.`;
}

/** The first of `kinds` the empire can't pay for, in words, or null. */
export function materialShortage(stock: readonly StockpileView[], kinds: readonly SupplyKind[]): string | null {
  const short = kinds.map((k) => stock.find((s) => s.kind === k)).find((s) => s && freeStock(s) < COST);
  return short ? shortageText(short) : null;
}

/** Whether new works have an input: more of it free than works leave alone, or some coming in (core `stockpile::has_input`). */
const hasInput = (s: StockpileView): boolean => freeStock(s) > KEPT || s.income.total > 0;

/** The first of `inputs` that a new Munitions Works or Chip Fab would lack, in the core's words (`stockpile::input_text`), or null. */
export function inputShortage(stock: readonly StockpileView[], inputs: readonly SupplyKind[]): string | null {
  const short = stock.find((s) => inputs.includes(s.kind) && !hasInput(s));
  return short ? `Needs more ${short.kind}: you have ${Math.max(0, freeStock(short))} free, and no more is coming in. ${short.hint}` : null;
}

/** The material a refusal is short of: "Needs 10 Steel: you have 4…" and "Needs more Steel: you have 4…" give Steel. Null for any other refusal. */
export const shortKind = (reason: string): SupplyKind | null =>
  (/\bneeds (?:\d+|more) (\w+): you have/i.exec(reason)?.[1] as SupplyKind | undefined) ?? null;
