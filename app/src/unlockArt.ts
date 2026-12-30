// The painted unlock miniatures (`assets/unlocks`, art direction A, user 2026-10-11): every building,
// faction replacement, wonder, tile improvement and technology effect as a hand-painted tabletop
// miniature, the same family as the city and unit art. Units reuse their own miniatures
// (`unitArt.ts`). One lookup for every surface that shows an unlock: research cards and their
// hovercards, the production list, the city panel, the era-up takeover and the Guide. All nine world
// wonders (the roster approved in #499) are painted; `UNPAINTED_WONDERS` lists any wonder whose painting
// is still owed (none now).
import type { BuildingKind, Faction, ImprovementKind, ProductionItem, TechId, UnitKind } from './types';
import { KESHIG_KIND, UNIT_NAME, pluralUnit } from './data';
import { unitMidUrl, unitMiniatureUrl, unitThumbUrl } from './unitArt';
import { resourceArtUrl } from './icons';
import { STRATEGIC_RESOURCES } from './resources';

export type UnlockArtSize = 64 | 128 | 256;

const files = import.meta.glob<string>('./assets/unlocks/*.png', { eager: true, query: '?url', import: 'default' });
const bySlug = new Map<string, Partial<Record<UnlockArtSize, string>>>();
for (const [path, url] of Object.entries(files)) {
  const m = /\/([a-z0-9-]+)-(64|128|256)\.png$/.exec(path);
  if (!m) continue;
  const entry = bySlug.get(m[1]) ?? {};
  entry[Number(m[2]) as UnlockArtSize] = url;
  bySlug.set(m[1], entry);
}

/** Every unlock's 64 px painting, for the background fetch (`artWarm.ts`). */
export function thumbArtUrls(): string[] {
  return [...bySlug.values()].flatMap((e) => (e[64] ? [e[64]] : []));
}

/** Every unlock's 128 px painting, warmed on dense screens (`artWarm.ts`): the tech tree's 2x files. */
export function midArtUrls(): string[] {
  return [...bySlug.values()].flatMap((e) => (e[128] ? [e[128]] : []));
}

/** The file for `slug` at `size`, else the nearest larger, else the nearest smaller; null if unpainted. */
export function slugUrl(slug: string, size: UnlockArtSize): string | null {
  const entry = bySlug.get(slug);
  if (!entry) return null;
  const order: UnlockArtSize[] = size === 64 ? [64, 128, 256] : size === 128 ? [128, 256, 64] : [256, 128, 64];
  for (const s of order) if (entry[s]) return entry[s]!;
  return null;
}

/** World wonders still waiting for their paintings (roster approved in #499; tracked in #687): every surface shows the wonder's icon,
 * and the map its far-tier badge, until the painting lands. Remove a wonder from this list when it is painted. */
export const UNPAINTED_WONDERS: readonly BuildingKind[] = [];

/** Faction buildings painted as their own piece (core `data::building_name_for`). */
const REPLACEMENTS: Partial<Record<Faction, Partial<Record<BuildingKind, true>>>> = {
  Switzerland: { Walls: true },
  Germany: { Forge: true },
  Athens: { Library: true },
  India: { Market: true },
  Egypt: { Granary: true },
  Rome: { Walls: true },
  Russia: { Mill: true },
  Inca: { Roadworks: true },
};

export function buildingArtSlug(building: BuildingKind, faction?: Faction): string {
  if (building === 'FertilizerWorks') return improvementArtSlug('Farm', true);
  if (building === 'ChipFab') return buildingArtSlug('Fab18');
  if (building === 'HaberBoschPlant') return buildingArtSlug('Factory');
  if (building === 'UpgradeWalls') return buildingArtSlug('Walls', faction);
  const base = `building-${building.toLowerCase()}`;
  return faction && REPLACEMENTS[faction]?.[building] ? `${base}-${faction.toLowerCase()}` : base;
}

const UPGRADED: Record<ImprovementKind, string> = { Farm: 'irrigated-farm', Pasture: 'ranch', Quarry: 'deep-quarry', Mine: 'deep-mine', LumberMill: 'lumber-mill', Aquaculture: 'aquaculture', FishingBoats: 'aquaculture', SaltpetreWorks: 'saltpetre-works', OilWell: 'oil-well', QuartzMine: 'quartz-mine' };
const LATER = new Set<ImprovementKind>(['LumberMill', 'Aquaculture', 'SaltpetreWorks', 'OilWell', 'QuartzMine']);
export function improvementArtSlug(improvement: ImprovementKind, upgraded = false): string {
  if (upgraded || LATER.has(improvement)) return `improvement-${UPGRADED[improvement]}`;
  return `improvement-${improvement === 'FishingBoats' ? 'fishing-boats' : improvement.toLowerCase()}`;
}

function unitUrl(unit: UnitKind, faction: Faction | undefined, size: UnlockArtSize): string | null {
  return size === 64 ? unitThumbUrl(unit, faction) : size === 128 ? unitMidUrl(unit, faction) ?? unitMiniatureUrl(unit, faction) : unitMiniatureUrl(unit, faction);
}

/** A production item's painting, or null if not yet painted. A project's is `project-<name>` (Gold, Science, Egypt's Grow). */
export function itemArtUrl(item: ProductionItem, faction: Faction | undefined, size: UnlockArtSize, upgraded = false): string | null {
  switch (item.kind) {
    case 'Unit': return unitUrl(item.unit, faction, size);
    case 'Building':
    case 'Wonder': return slugUrl(buildingArtSlug(item.building, faction), size) ?? slugUrl(buildingArtSlug(item.building), size);
    case 'Improvement': return slugUrl(improvementArtSlug(item.improvement, upgraded), size);
    case 'Project': return slugUrl(`project-${item.project.toLowerCase()}`, size);
    default: return null;
  }
}

const UNIT_BY_PLURAL: [RegExp, UnitKind][] = [
  // Longest name first, so "Trench Infantry" is found before the "Infantry" inside it.
  ...(Object.entries(UNIT_NAME) as [UnitKind, string][])
    .sort(([, a], [, b]) => b.length - a.length)
    .map(([kind, name]): [RegExp, UnitKind] => [new RegExp(`\\b(${pluralUnit(name)}|${name})\\b`), kind]),
  // The Mongols' upgrade line names their piece ("Horsemen can upgrade to Keshigs", `factionEffectLabel`).
  [/\bKeshigs?\b/, KESHIG_KIND],
];

/** The painting for one research effect line (core `data::tech_card_effects`). A unit upgrade line
 * ("Spearmen can upgrade to Phalangites") shows the unit it upgrades to; an improvement upgrade
 * line its upgraded improvement; every other effect its own painting. */
export function effectArtSlugOrUnit(tech: TechId, label: string): { slug: string } | { unit: UnitKind } | null {
  if (label.startsWith('Shared Food bonus')) return { slug: 'project-food' };
  if (tech === 'RecursiveAi' && /reveal.*map/i.test(label)) return { slug: 'effect-recursiveai-map' };
  if (tech === 'NuclearFission') return { slug: 'effect-fusionpower' };
  if (tech === 'StealthTechnology') {
    if (/^Jet Fighters can upgrade/.test(label)) return { unit: 'StealthFighter' };
    if (/^Jet Bombers can upgrade/.test(label)) return { unit: 'StealthBomber' };
    return { slug: 'effect-quantumcomputing' };
  }
  // Air Power's Biplane line names no unit (the card unlocks both): it shows the Fighter, the default line.
  if (tech === 'AirPower' && /^Each Biplane can upgrade/.test(label)) return { unit: 'Fighter' };
  const upgradeTo = /can upgrade to (.+)$/.exec(label);
  if (upgradeTo) {
    const hit = UNIT_BY_PLURAL.find(([re]) => re.test(upgradeTo[1]));
    return hit ? { unit: hit[1] } : null;
  }
  if (/^Wheat Farms and Pastures upgrade/.test(label)) return { slug: improvementArtSlug('Farm', true) };
  if (/^Can build Farms\b/.test(label)) return { slug: improvementArtSlug('Farm') };
  if (/^Can build Mines\b/.test(label)) return { slug: improvementArtSlug('Mine') };
  if (/^Can build Lumber Mills\b/.test(label)) return { slug: improvementArtSlug('LumberMill') };
  if (/^Can build Aquaculture\b/.test(label)) return { slug: improvementArtSlug('Aquaculture') };
  if (/^Fishing Boats upgrade/.test(label)) return { slug: improvementArtSlug('FishingBoats', true) };
  if (/^Mines upgrade/.test(label)) return { slug: improvementArtSlug('Mine', true) };
  if (/^Quarries upgrade/.test(label)) return { slug: improvementArtSlug('Quarry', true) };
  // The second lines of rules 120 borrow a painting that shows the rule, never the card's own unit or building.
  // Replaceable Parts's, Flight's and Mass Mobilisation's lines have none that fits within one era: they fall through to their own slug and draw the row's icon until painted (owed).
  if (/^Pastures \+1/.test(label)) return { slug: improvementArtSlug('Pasture') };
  if (/free of upkeep$/.test(label)) return { slug: 'project-gold' };
  if (tech === 'Education') return { slug: 'project-science' };
  if (/^Upgrade Gold/.test(label)) return { slug: 'effect-militaryengineering' };
  if (tech === 'Banking') return { slug: 'project-gold' };
  if (tech === 'Cannonry') return { slug: 'effect-metallurgy' };
  if (/\bUniversity\b/.test(label)) return { slug: buildingArtSlug('University') };
  // One painting per rule: a row names its own building or improvement, so two rows of a card never share an image.
  if (/\bGranary\b/.test(label)) return { slug: buildingArtSlug('Granary') };
  if (/\bWorkshop\b/.test(label)) return { slug: buildingArtSlug('Workshop') };
  if (/\bLibrary\b/.test(label)) return { slug: buildingArtSlug('Library') };
  if (/\bMarket\b/.test(label)) return { slug: buildingArtSlug('Market') };
  if (/\bBank\b/.test(label)) return { slug: buildingArtSlug('Bank') };
  if (/^Roadworks link/.test(label)) return { slug: buildingArtSlug('Roadworks') };
  if (/^Each improved Iron deposit gives/.test(label)) return { slug: improvementArtSlug('Mine') };
  if (/^Mines (?:on a resource )?\+1/.test(label)) return { slug: improvementArtSlug('Mine', true) };
  if (/^Factories\b/.test(label)) return { slug: buildingArtSlug('Factory') };
  if (tech === 'CropRotation') return { slug: buildingArtSlug('Granary') };
  if (tech === 'Combustion') return { slug: improvementArtSlug('OilWell') };
  if (tech === 'MilitaryScience') return { slug: 'effect-militaryengineering' };
  if (tech === 'Philosophy') return { slug: buildingArtSlug('GreatLibrary') };
  if (tech === 'CodeOfLaws') return { slug: 'effect-codeoflaws-claim' };
  return { slug: `effect-${tech.toLowerCase()}` };
}

export function effectArtUrl(tech: TechId, label: string, faction: Faction | undefined, size: UnlockArtSize): string | null {
  // A resource reveal ("Reveals Niter on the map") shows the resource's own painting, like a unit row shows its unit.
  const revealed = STRATEGIC_RESOURCES.find((resource) => label.startsWith(`Reveals ${resource} on the map`));
  if (revealed) return resourceArtUrl(revealed, size);
  const art = effectArtSlugOrUnit(tech, label);
  if (!art) return null;
  return 'unit' in art ? unitUrl(art.unit, faction, size) : slugUrl(art.slug, size);
}

/** The painting of one research-card unlock (`techCardUnlocks`) or unlock-card tile: its item's, or its effect line's. */
export function unlockEntryArt(item: ProductionItem | null | undefined, label: string, tech: TechId, faction: Faction | undefined, size: UnlockArtSize): string | null {
  return item ? itemArtUrl(item, faction, size) : effectArtUrl(tech, label, faction, size);
}
