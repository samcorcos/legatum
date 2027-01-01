import type { StockpileView, SupplyKind } from '../types';

/** One row of `PlayerView.stockpiles`. `income`: its total, or one line per source, the same every turn unless `coming` says otherwise. */
export function stockRow(kind: SupplyKind, held: number, { aside = 0, income = 0, hint = `How to earn ${kind}.`, revealed = true, ...over }: {
  aside?: number; income?: number | [string, number][];
} & Partial<Pick<StockpileView, 'hint' | 'revealed' | 'revealed_by' | 'deposits' | 'coming' | 'works'>> = {}): StockpileView {
  const parts: [string, number][] = typeof income === 'number' ? (income ? [[`${kind} near Bern`, income]] : []) : income;
  const total = parts.reduce((n, [, v]) => n + v, 0);
  return { kind, revealed, held, ...(aside ? { set_aside: aside } : {}), income: { total, parts }, coming: Array.from({ length: 60 }, (_, i) => total * (i + 1)), hint, ...over };
}
