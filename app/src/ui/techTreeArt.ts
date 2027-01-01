// The paintings the tech tree shows the moment it opens: one per benefit on every card, for the player's own
// people. `artWarm.ts` fetches these first, ahead of the whole small-art set, which on a dense screen is several
// megabytes and was still arriving when the tree first opened.
import { unlockEntryArt } from '../unlockArt';
import { treeTechs } from '../data';
import { techCardUnlocks } from './techCardUnlocks';
import type { Faction, ResearchView } from '../types';

/** The file each card benefit shows, as `BenefitArt` in TechTree.tsx picks it: 128 px, or 256 px on a dense screen. */
export function techTreeArtUrls(research: ResearchView, faction: Faction, dense: boolean, industry = false): string[] {
  const urls = new Set<string>();
  // The catalog lists every technology either mode has; the tree shows only this mode's.
  const tree = new Set(treeTechs(industry));
  for (const { tech } of research.catalog.filter((c) => tree.has(c.tech)))
    for (const entry of techCardUnlocks(research, tech, faction, industry)) {
      const url = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, dense ? 256 : 128);
      if (url) urls.add(url);
    }
  return [...urls];
}
