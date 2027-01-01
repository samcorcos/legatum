import { namedUnitHistory } from './namedUnitHistory';
import { namedBuildingHistory } from './namedBuildingHistory';
import { BUILDING_HISTORY } from './buildingHistory';
import { FACTIONS, SPECIAL_UNIT, BUILDING_KINDS, factionItemName, itemName } from './data';
import { karakorum, keshig } from './pilotHistory';
import type { Faction, ProductionItem } from './types';
import { UNIT_HISTORY } from './unitHistory';
import { worldWonderHistory, type HistoryReading } from './wonderHistory';

const namedHistory = new Map<string, HistoryReading>(Object.entries({ Keshig: keshig, ...namedUnitHistory, ...namedBuildingHistory }));

export const namedPieces = FACTIONS.flatMap(people => {
  const unit = SPECIAL_UNIT[people];
  const items: Extract<ProductionItem, { kind: 'Unit' | 'Building' }>[] = [{ kind: 'Unit', unit }];
  for (const building of BUILDING_KINDS) {
    if (factionItemName(people, building)) items.push({ kind: 'Building', building });
  }
  return items.map(item => {
    const name = itemName(item, people);
    return { name, people, item, article: namedHistory.get(name)! };
  });
});
export const cityHistory = new Map<string, HistoryReading>([['Karakorum', karakorum]]);

/** The same build slot can have different names and histories for different peoples. */
export function historyOf(item: ProductionItem, owner?: Faction): HistoryReading | undefined {
  if (item.kind === 'Wonder') return worldWonderHistory(item.building);
  if (item.kind !== 'Unit' && item.kind !== 'Building') return undefined;
  return namedHistory.get(itemName(item, owner)) ?? (item.kind === 'Unit'
    ? UNIT_HISTORY[item.unit]
    : BUILDING_HISTORY[item.building] ?? worldWonderHistory(item.building));
}
