import { describe, expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, IMPROVEMENT_KINDS, UNIT_KINDS } from '../../data';
import { iconUrl } from '../../icons';
import type { BuildingKind, ProductionItem } from '../../types';
import { pictureArt, pictureIcon } from './itemPicture';

describe('a build picture', () => {
  it('every production option has a painting or an icon that resolves, for every people', () => {
    const items: ProductionItem[] = [
      ...UNIT_KINDS.map((unit): ProductionItem => ({ kind: 'Unit', unit })),
      ...BUILDING_KINDS.map((building): ProductionItem => ({ kind: 'Building', building })),
      ...BUILDING_KINDS.map((building): ProductionItem => ({ kind: 'Wonder', building, tile: { q: 0, r: 0 } })),
      ...IMPROVEMENT_KINDS.map((improvement): ProductionItem => ({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } })),
      ...(['Gold', 'Science', 'Food', 'Grow'] as const).map((project): ProductionItem => ({ kind: 'Project', project })),
    ];
    const bare: string[] = [];
    for (const faction of FACTIONS) for (const item of items) {
      if (!pictureArt(item, faction, 46) && !iconUrl(pictureIcon(item, faction))) bare.push(`${faction} ${JSON.stringify(item)}`);
    }
    expect(bare).toEqual([]);
  });

  it('a building an older save still queues (no longer in the game) gets an icon, not an empty circle', () => {
    const old = { kind: 'Building', building: 'Castle' as BuildingKind } as ProductionItem;
    expect(pictureArt(old, 'Switzerland', 46)).toBeNull();
    expect(iconUrl(pictureIcon(old, 'Switzerland'))).not.toBeNull();
  });
});
