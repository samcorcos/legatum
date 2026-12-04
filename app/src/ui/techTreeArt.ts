// The paintings the tech tree shows the moment it opens: one per benefit on every card, for the player's own
// people. `artWarm.ts` fetches these first, ahead of the whole small-art set, which on a dense screen is several
// megabytes and was still arriving when the tree first opened.
import { unlockEntryArt } from '../unlockArt';
import { techCardUnlocks } from './techCardUnlocks';
import type { Faction, ResearchView } from '../types';

/** The file each card benefit shows, as `CardBenefit` in TechTree.tsx picks it: 64 px, or 128 px on a dense screen. */
export function techTreeArtUrls(research: ResearchView, faction: Faction, dense: boolean): string[] {
  const urls = new Set<string>();
  for (const { tech } of research.catalog)
    for (const entry of techCardUnlocks(research, tech, faction)) {
      const url = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, dense ? 128 : 64);
      if (url) urls.add(url);
    }
  return [...urls];
}
