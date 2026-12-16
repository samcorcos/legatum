// What a build's picture is drawn from: its painting when one exists, else an engraved icon that always resolves (the
// item's own, its building line's, then its kind's), so no card or row shows an empty circle.
import { BUILDING_STATS, itemIcon } from '../../data';
import { iconUrl } from '../../icons';
import type { Faction, ProductionItem } from '../../types';
import { itemArtUrl } from '../../unlockArt';
import { unitCardUrl } from '../../unitArt';

export function pictureArt(item: ProductionItem, faction: Faction | undefined, size: number): string | null {
  return item.kind === 'Unit' ? unitCardUrl(item.unit, faction) ?? itemArtUrl(item, faction, 128) : itemArtUrl(item, faction, size > 64 ? 256 : 128);
}

export function pictureIcon(item: ProductionItem, faction: Faction | undefined): string {
  const tries = [itemIcon(item, faction)];
  if (item.kind === 'Building' || item.kind === 'Wonder') {
    for (let b = BUILDING_STATS[item.building]?.predecessor; b; b = BUILDING_STATS[b]?.predecessor) tries.push(itemIcon({ kind: 'Building', building: b }, faction));
  }
  tries.push(item.kind === 'Unit' ? 'fortify' : item.kind === 'Improvement' ? 'mark-found' : item.kind === 'Project' ? 'yield-production' : 'city');
  return tries.find((name) => iconUrl(name)) ?? 'city';
}
