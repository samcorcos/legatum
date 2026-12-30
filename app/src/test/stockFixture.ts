import { KEPT } from '../stockpile';
import type { StockpileView, SupplyKind } from '../types';

/** One row of `PlayerView.stockpiles`. `income`: its total, or one line per source. */
export function stockRow(kind: SupplyKind, held: number, { aside = 0, keep = KEPT, income = 0, hint = `How to earn ${kind}.`, revealed = true, ...over }: {
  aside?: number; income?: number | [string, number][];
} & Partial<Pick<StockpileView, 'hint' | 'revealed' | 'keep' | 'works_take' | 'comes_in' | 'revealed_by' | 'deposits'>> = {}): StockpileView {
  const parts: [string, number][] = typeof income === 'number' ? (income ? [[`${kind} near Bern`, income]] : []) : income;
  const comesIn = parts.reduce((n, [, v]) => n + Math.max(0, v), 0);
  return { kind, revealed, held, keep, ...(comesIn ? { comes_in: comesIn } : {}), ...(aside ? { set_aside: aside } : {}), income: { total: parts.reduce((n, [, v]) => n + v, 0), parts }, hint, ...over };
}
