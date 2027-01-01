import { BUILDING_HISTORY } from './buildingHistory';
import { itemName } from './data';
import { karakorum, keshig } from './pilotHistory';
import type { Faction, ProductionItem } from './types';
import { UNIT_HISTORY } from './unitHistory';
import { worldWonderHistory, type HistoryReading } from './wonderHistory';

export const namedHistory = new Map<string, HistoryReading>([['Keshig', keshig]]);
export const cityHistory = new Map<string, HistoryReading>([['Karakorum', karakorum]]);

/** The same build slot can have different names and histories for different peoples. */
export function historyOf(item: ProductionItem, owner?: Faction): HistoryReading | undefined {
  if (item.kind === 'Wonder') return worldWonderHistory(item.building);
  if (item.kind !== 'Unit' && item.kind !== 'Building') return undefined;
  return namedHistory.get(itemName(item, owner)) ?? (item.kind === 'Unit'
    ? UNIT_HISTORY[item.unit]
    : BUILDING_HISTORY[item.building] ?? worldWonderHistory(item.building));
}
