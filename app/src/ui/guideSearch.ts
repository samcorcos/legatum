import { BUILDING_HISTORY } from '../buildingHistory';
import { FACTION_INFO, itemName } from '../data';
import { UNIT_HISTORY } from '../unitHistory';
import type { Faction } from '../types';
import { searchDestinations, type Destination } from './commandDestinations';
import { ruleTopics } from './commandTopics';
import { guideContext, type GuideRulesContext } from './guideContext';
import { guideTopics } from './guideIndex';
import { allReferenceEntries, entryArtUrl, type ReferenceEntry } from './guideCatalog';
import type { GuideSection } from './guideState';

export interface GuideSearchItem extends Destination {
  /** Optional thumbnail / icon for Reference search results. */
  art?: { img?: string | null; icon?: string; faction?: Faction };
  /** Target navigation inside the Guide so callers can push onto the Back stack cleanly. */
  target: { section: GuideSection; heading: string | null };
}

const norm = (s: string) => s.toLowerCase().replace(/\s+/g, ' ').trim();

function entryArt(entry: ReferenceEntry): GuideSearchItem['art'] {
  if (entry.kind === 'people') return { faction: entry.people };
  if (entry.kind === 'resource') return { icon: `resource-${entry.resource.toLowerCase()}` };
  const img = entryArtUrl(entry, 128);
  return img ? { img } : undefined;
}

/**
 * Unified search index for How to Play: combines `ruleTopics()` (game-independent rules catalog) and `guideTopics()`
 * (all Guide chapters, headings, terms and bold rules), showing ONE result per named thing.
 */
export function buildGuideSearchIndex(
  ctx: GuideRulesContext = guideContext(),
  navigate: (target: { section: GuideSection; heading: string | null }) => void = () => {},
): GuideSearchItem[] {
  const entries = allReferenceEntries(ctx);
  const byTitle = new Map(entries.map((e) => [norm(e.id), e]));
  const byName = new Map(entries.map((e) => [norm(e.name), e]));
  // Capture fallback Reference targets for faction-renamed items without their own article (e.g. Russia's Conscript -> Musketman).
  const fallbackRefByName = new Map<string, ReferenceEntry>();

  const ruleRows = ruleTopics(ctx, {
    guide: (section, heading) => () => navigate({ section, heading }),
    supply: (kind) => {
      const entry = entries.find((e) => e.kind === 'resource' && e.resource === kind);
      return entry
        ? () => navigate({ section: 'history', heading: entry.id })
        : () => navigate({ section: 'cities', heading: 'Resources: strategic resources begin with Iron' });
    },
    tech: (id) => {
      const entry = entries.find((e) => e.kind === 'technology' && e.tech === id);
      return entry
        ? () => navigate({ section: 'history', heading: entry.id })
        : () => navigate({ section: 'cities', heading: 'Research with a purpose' });
    },
    item: (it, people, _requires, fallback) => {
      const name = itemName(it, people);
      const entry = byName.get(norm(name));
      if (entry) return () => navigate({ section: 'history', heading: entry.id });
      const baseTitle = it.kind === 'Unit' ? UNIT_HISTORY[it.unit]?.title : it.kind === 'Building' ? BUILDING_HISTORY[it.building]?.title : undefined;
      const baseEntry = baseTitle ? byTitle.get(norm(baseTitle)) : undefined;
      if (baseEntry) {
        fallbackRefByName.set(norm(name), baseEntry);
        return () => navigate({ section: 'history', heading: baseEntry.id });
      }
      return fallback;
    },
  });

  // Track which Reference entries are already covered by a ruleTopics row (so each thing appears once).
  const coveredTitles = new Set<string>();
  const items: GuideSearchItem[] = [];

  for (const row of ruleRows) {
    const rowKey = norm(row.label);
    const entry = byName.get(rowKey);
    const fallbackRef = !entry ? fallbackRefByName.get(rowKey) : undefined;
    let target: { section: GuideSection; heading: string | null };
    let matchedRef: ReferenceEntry | undefined;
    if (entry && (entry.kind === 'unit' || entry.kind === 'technology' || entry.kind === 'building' || entry.kind === 'wonder' || entry.kind === 'resource')) {
      coveredTitles.add(norm(entry.id));
      target = { section: 'history', heading: entry.id };
      matchedRef = entry;
    } else if (fallbackRef) {
      target = { section: 'history', heading: fallbackRef.id };
      matchedRef = fallbackRef;
    } else {
      target = row.detail === 'Improvement'
        ? { section: 'cities', heading: 'Improvements: resources and terrain' }
        : row.detail === 'Terrain'
          ? { section: 'combat', heading: 'Sight and terrain' }
          : row.detail === 'Promotion'
            ? { section: 'combat', heading: 'Veterans' }
            : row.label === 'Siege'
              ? { section: 'combat', heading: 'Walls levels' }
              : row.detail === 'Resource' || row.detail === 'Strategic resource'
                ? { section: 'cities', heading: 'Resources: strategic resources begin with Iron' }
                : row.detail === 'Industry good'
                  ? { section: 'cities', heading: 'Steel, Munitions, Machines and Microchips' }
                  : { section: 'cities', heading: 'Growth and production' };
    }
    items.push({
      ...row,
      aliases: matchedRef ? `${row.aliases} ${matchedRef.id}`.trim() : row.aliases,
      art: matchedRef ? entryArt(matchedRef) : undefined,
      target,
      go: () => navigate(target),
    });
  }

  // Add historical cities (not in ruleTopics) as clean single entries.
  for (const entry of entries) {
    if (entry.kind !== 'city') continue;
    coveredTitles.add(norm(entry.id));
    const target = { section: 'history' as const, heading: entry.id };
    items.push({
      label: entry.name,
      detail: `Historical city · ${FACTION_INFO[entry.people].name}`,
      aliases: entry.id,
      topic: true,
      text: [entry.article.summary],
      body: [entry.article.summary, ...(entry.article.more ?? [])],
      target,
      go: () => navigate(target),
    });
  }

  // Index items by Reference title AND normalized label so History headings and repeated bold bullets
  // (e.g. "Special units" or "Aircraft" lines) fold into the single entity row without duplication.
  const itemByRefTitle = new Map<string, GuideSearchItem>();
  const itemByName = new Map<string, GuideSearchItem>();
  for (const item of items) {
    if (item.target.section === 'history' && item.target.heading) {
      itemByRefTitle.set(norm(item.target.heading), item);
    }
    const labelKey = norm(item.label);
    if (!itemByName.has(labelKey)) itemByName.set(labelKey, item);
  }

  // Merge Guide chapters, headings, terms, peoples and bold rules — folding duplicates onto their single row.
  for (const g of guideTopics()) {
    const key = norm(g.label);
    const refMatch = byTitle.get(key);
    if (refMatch) {
      const existing = itemByRefTitle.get(key);
      if (existing) {
        existing.body = [...(existing.body ?? []), ...(g.body ?? [])];
        continue;
      }
      if (refMatch.kind === 'people') {
        coveredTitles.add(key);
        continue;
      }
      if (coveredTitles.has(key)) continue;
      const target = { section: 'history' as const, heading: refMatch.id };
      const added: GuideSearchItem = {
        ...g,
        label: refMatch.name,
        aliases: `${g.aliases} ${refMatch.id}`.trim(),
        art: entryArt(refMatch),
        target,
        go: () => navigate(target),
      };
      items.push(added);
      itemByRefTitle.set(key, added);
      itemByName.set(norm(added.label), added);
      continue;
    }

    // Fold repeated named entities from prose lists (unique units under "Special units", Fighter/Bomber under "Aircraft", etc.).
    const existingByName = g.detail !== 'Guide' ? itemByName.get(key) : undefined;
    if (existingByName) {
      if (g.body?.length) existingByName.body = [...(existingByName.body ?? []), ...g.body];
      if (g.aliases) existingByName.aliases = `${existingByName.aliases} ${g.aliases}`.trim();
      continue;
    }

    // For a People row from `The peoples`, attach its faction seal and History article text so searching finds it once.
    const peopleEntry = g.detail === 'People' ? byName.get(key) : undefined;
    const peopleHist = peopleEntry?.kind === 'people' ? peopleEntry.article : undefined;
    const target = { section: g.guideSection, heading: g.guideHeading };
    const added: GuideSearchItem = {
      ...g,
      aliases: peopleHist ? `${g.aliases} ${peopleHist.title}`.trim() : g.aliases,
      body: peopleHist ? [...(g.body ?? []), peopleHist.summary, ...(peopleHist.more ?? [])] : g.body,
      art: peopleEntry ? entryArt(peopleEntry) : undefined,
      target,
      go: () => navigate(target),
    };
    items.push(added);
    if (!itemByName.has(key)) itemByName.set(key, added);
  }

  return items;
}

/** Search How to Play using the shared `searchDestinations` ranking. */
export function searchGuide(items: GuideSearchItem[], query: string): GuideSearchItem[] {
  if (!query.trim()) return [];
  return searchDestinations(items, query) as GuideSearchItem[];
}
