import type { StockpileView, SupplyKind, UnitView } from '../types';

/** One row of `PlayerView.stockpiles`. `income`: its total, or one line per source, the same every turn unless `coming` says otherwise. */
export function stockRow(kind: SupplyKind, held: number, { aside = 0, income = 0, hint = `How to earn ${kind}.`, revealed = true, ...over }: {
  aside?: number; income?: number | [string, number][];
} & Partial<Pick<StockpileView, 'hint' | 'revealed' | 'revealed_by' | 'deposits' | 'coming' | 'works'>> = {}): StockpileView {
  const parts: [string, number][] = typeof income === 'number' ? (income ? [[`${kind} near Bern`, income]] : []) : income;
  const total = parts.reduce((n, [, v]) => n + v, 0);
  return { kind, revealed, held, ...(aside ? { set_aside: aside } : {}), income: { total, parts }, coming: Array.from({ length: 60 }, (_, i) => total * (i + 1)), hint, ...over };
}

/** A Cavalry unit that can go all the way to Autonomous Armour, as the core describes it. */
export const CAVALRY_TO_ROBOTS: Partial<UnitView> = {
  kind: 'Cavalry', upgrade_to: 'AutonomousArmour', upgrade_steps: ['EarlyTank', 'MainBattleTank', 'AutonomousArmour'], upgrade_cost: 480,
  upgrade_breakdown: { total: 480, parts: [['Base upgrade Gold', 160], ['Base upgrade Gold', 160], ['Base upgrade Gold', 160]] },
  upgrade_need: null, upgrade_supply_needs: [{ kind: 'Microchips', amount: 30 }], upgrade_supply_blocker: null, upgrade_held_back: null,
};

/** An Archer with no Steel in stock: Composite Archer now, Crossbowman once it has Steel, as the core describes it. */
export const ARCHER_WITHOUT_STEEL: Partial<UnitView> = {
  kind: 'Archer', upgrade_to: 'CompositeArcher', upgrade_steps: ['CompositeArcher'], upgrade_cost: 36, upgrade_breakdown: { total: 36, parts: [['Base upgrade Gold', 36]] },
  upgrade_need: null, upgrade_supply_needs: [], upgrade_supply_blocker: null, upgrade_held_back: null,
  upgrade_full_plan: { to: 'Crossbowman', steps: ['CompositeArcher', 'Crossbowman'], breakdown: { total: 96, parts: [['Base upgrade Gold', 36], ['Base upgrade Gold', 60]] } },
};
