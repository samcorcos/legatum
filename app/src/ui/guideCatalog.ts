import {
  BUILDING_NAME,
  CLASS_NAME,
  ERA_NAMES,
  FACTION_INFO,
  GREAT_WORKS,
  NO_CLASS_BONUS,
  RULES,
  TECH_ERA,
  UNIT_KINDS,
  UNIT_NAME,
  UNIT_STATS,
  availableToPlayer,
  builtInSiege,
  costInFactionYield,
  costYield,
  effectiveUnitCost,
  eraName,
  eraWords,
  firesIndirect,
  hasUnlimitedAirRange,
  itemDescription,
  itemName,
  specialUnit,
  specialUnitEdge,
  specialUnitGuideNote,
  techName,
  treeTechs,
  unitClass,
  unitEraTier,
  unitRequires,
  unitStatsFor,
} from '../data';
import { BUILDING_HISTORY, buildingsWithHistory } from '../buildingHistory';
import { cityHistory, namedPieces, peopleReading } from '../historyLookup';
import { PEOPLE_HISTORY } from '../peopleHistory';
import { RESOURCE_HISTORY } from '../resourceHistory';
import { MATERIALS, RESOURCE_INFO, isStrategic, unitCosts, unitSupplyLine } from '../resources';
import { TECHNOLOGY_HISTORY } from '../technologyHistory';
import { UNIT_HISTORY } from '../unitHistory';
import { buildingArtSlug, itemArtUrl, slugUrl } from '../unlockArt';
import { unitMidUrl, unitMiniatureUrl } from '../unitArt';
import { worldWonderHistory, type HistoryReading } from '../wonderHistory';
import type { BuildingKind, Cost, Faction, Resource, SupplyKind, TechId, UnitKind } from '../types';
import type { GuideRulesContext } from './guideContext';
import type { GuideSection, ReferenceCategory } from './guideState';

export type ReferenceEntry =
  | { kind: 'unit'; id: string; unit: UnitKind; people?: Faction; name: string; eraTier: number; article: HistoryReading }
  | { kind: 'technology'; id: string; tech: TechId; name: string; eraTier: number; article: HistoryReading }
  | { kind: 'building'; id: string; building: BuildingKind; people?: Faction; name: string; eraTier: number; article: HistoryReading }
  | { kind: 'wonder'; id: string; building: BuildingKind; name: string; eraTier: number; article: HistoryReading }
  | { kind: 'resource'; id: string; resource: SupplyKind; name: string; eraTier: number; article: HistoryReading }
  | { kind: 'people'; id: string; people: Faction; name: string; article: HistoryReading }
  | { kind: 'city'; id: string; city: string; people: Faction; name: string; article: HistoryReading };

export const REFERENCE_CATEGORIES: { id: ReferenceCategory; label: string }[] = [
  { id: 'units', label: 'Units' },
  { id: 'technologies', label: 'Technologies' },
  { id: 'buildings', label: 'Buildings' },
  { id: 'wonders', label: 'Wonders' },
  { id: 'resources', label: 'Resources' },
];

export const UNIT_CLASS_FILTERS: { id: string; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'Melee', label: 'Melee' },
  { id: 'Ranged', label: 'Ranged' },
  { id: 'Mounted', label: 'Mounted' },
  { id: 'Air', label: 'Air' },
  { id: 'Civilian', label: 'Civilian' },
  { id: 'Unique', label: 'Unique' },
];

const normalizeKey = (s: string) => s.toLowerCase().replace(/\s+/g, ' ').trim();

/** Live Science cost of a technology under Industry or Standard rules (matches core `eras::tech_def`). */
export function techScienceCost(tech: TechId, industry: boolean): number | undefined {
  const ind = RULES.industry.techs as Partial<Record<TechId, { cost: number }>>;
  const base = RULES.techs as Partial<Record<TechId, { cost: number }>>;
  return ((industry ? ind[tech] : undefined) ?? base[tech])?.cost;
}

function buildingEraTier(building: BuildingKind, industry: boolean): number {
  const req = (industry && (RULES.industry.requires as Partial<Record<BuildingKind, TechId>>)[building])
    || (RULES.buildingStats as Record<BuildingKind, { requires: TechId | null }>)[building]?.requires;
  return req ? TECH_ERA[req] : 0;
}

const RESOURCE_ERA_ORDER: Partial<Record<SupplyKind, number>> = {
  Iron: 1,
  Niter: 3,
  Coal: 4,
  Oil: 5,
  Silicon: 7,
  Steel: 2,
  Munitions: 3,
  Machines: 5,
  Microchips: 7,
};

/** Every Reference entry available under the active rules context. Single source of truth for directory, detail pages and search. */
export function allReferenceEntries(ctx: GuideRulesContext): ReferenceEntry[] {
  const out: ReferenceEntry[] = [];

  for (const unit of Object.keys(UNIT_HISTORY) as UnitKind[]) {
    const article = UNIT_HISTORY[unit];
    if (!article) continue;
    out.push({ kind: 'unit', id: article.title, unit, name: UNIT_NAME[unit], eraTier: unitEraTier(unit), article });
  }
  for (const piece of namedPieces) {
    if (piece.item.kind === 'Unit' && piece.item.unit === specialUnit(piece.people)) {
      out.push({
        kind: 'unit',
        id: piece.article.title,
        unit: piece.item.unit,
        people: piece.people,
        name: piece.name,
        eraTier: unitEraTier(piece.item.unit),
        article: piece.article,
      });
    }
  }

  for (const tech of treeTechs(ctx.industry)) {
    const article = TECHNOLOGY_HISTORY[tech];
    if (!article) continue;
    out.push({ kind: 'technology', id: article.title, tech, name: techName(tech, ctx.industry), eraTier: TECH_ERA[tech], article });
  }

  for (const building of buildingsWithHistory(ctx.industry)) {
    const article = BUILDING_HISTORY[building];
    if (!article) continue;
    out.push({ kind: 'building', id: article.title, building, name: BUILDING_NAME[building], eraTier: buildingEraTier(building, ctx.industry), article });
  }
  for (const piece of namedPieces) {
    if (piece.item.kind === 'Building') {
      out.push({
        kind: 'building',
        id: piece.article.title,
        building: piece.item.building,
        people: piece.people,
        name: piece.name,
        eraTier: buildingEraTier(piece.item.building, ctx.industry),
        article: piece.article,
      });
    }
  }

  for (const building of GREAT_WORKS) {
    const article = worldWonderHistory(building);
    if (!article) continue;
    out.push({ kind: 'wonder', id: article.title, building, name: BUILDING_NAME[building], eraTier: buildingEraTier(building, ctx.industry), article });
  }

  for (const kind of MATERIALS) {
    if (!ctx.industry && !isStrategic(kind as Resource)) continue;
    const article = RESOURCE_HISTORY[kind];
    if (!article) continue;
    const label = kind in RESOURCE_INFO ? RESOURCE_INFO[kind as Resource].name : kind;
    out.push({ kind: 'resource', id: article.title, resource: kind, name: label, eraTier: RESOURCE_ERA_ORDER[kind] ?? 0, article });
  }

  for (const people of Object.keys(PEOPLE_HISTORY) as Faction[]) {
    const article = peopleReading(people);
    out.push({ kind: 'people', id: article.title, people, name: FACTION_INFO[people].name, article });
  }

  for (const [city, article] of cityHistory) {
    out.push({ kind: 'city', id: article.title, city, people: article.people, name: city, article });
  }

  return out;
}

/** Look up a Reference entry by its History heading ("History of the Combat Drone") or plain name ("Combat Drone"). */
export function findReferenceEntry(nameOrTitle: string, ctx: GuideRulesContext): ReferenceEntry | undefined {
  const key = normalizeKey(nameOrTitle);
  const all = allReferenceEntries(ctx);
  return all.find((e) => normalizeKey(e.id) === key) ?? all.find((e) => normalizeKey(e.name) === key);
}

/** Category of an entry for breadcrumb navigation back to the Reference directory. */
export function entryCategory(entry: ReferenceEntry): ReferenceCategory | null {
  switch (entry.kind) {
    case 'unit': return 'units';
    case 'technology': return 'technologies';
    case 'building': return 'buildings';
    case 'wonder': return 'wonders';
    case 'resource': return 'resources';
    default: return null;
  }
}

/** Entries belonging to one Reference directory tab. */
export function categoryEntries(category: ReferenceCategory, ctx: GuideRulesContext): ReferenceEntry[] {
  const all = allReferenceEntries(ctx);
  switch (category) {
    case 'units': return all.filter((e) => e.kind === 'unit');
    case 'technologies': return all.filter((e) => e.kind === 'technology');
    case 'buildings': return all.filter((e) => e.kind === 'building');
    case 'wonders': return all.filter((e) => e.kind === 'wonder');
    case 'resources': return all.filter((e) => e.kind === 'resource');
  }
}

/** Painted miniature URL for an entry card or hero header, when one exists. */
export function entryArtUrl(entry: ReferenceEntry, size: 128 | 256 = 128): string | null {
  switch (entry.kind) {
    case 'unit':
      return size === 256
        ? unitMiniatureUrl(entry.unit, entry.people) ?? unitMidUrl(entry.unit, entry.people)
        : unitMidUrl(entry.unit, entry.people) ?? unitMiniatureUrl(entry.unit, entry.people);
    case 'building':
      return slugUrl(buildingArtSlug(entry.building, entry.people), size) ?? itemArtUrl({ kind: 'Building', building: entry.building }, entry.people, size);
    case 'wonder':
      return itemArtUrl({ kind: 'Building', building: entry.building }, undefined, size);
    default:
      return null;
  }
}

export interface UnitLink {
  label: string;
  sublabel?: string;
  section: GuideSection;
  heading: string;
  img?: string | null;
  icon?: string;
}

export interface UnitReferenceFacts {
  cost: number;
  costUnit: 'Food' | 'Production';
  materials: readonly Cost[];
  strength: number;
  ranged: number;
  range: number;
  unlimitedRange: boolean;
  moves: number | null;
  eraLabel: string;
  classLabel: string;
  tags: string[];
  blurb: string;
  worksNote: string | null;
  unavailableNote: string | null;
  factionNote: string | null;
  requiresTech: UnitLink | null;
  materialLinks: UnitLink[];
  upgradesFrom: UnitLink[];
  upgradesTo: UnitLink | null;
  replacements: UnitLink[];
  replaces: UnitLink | null;
  peopleLink: UnitLink | null;
  ruleLinks: UnitLink[];
}

/** Structured live stats and cross-links for a unit entry (standard or faction unique). Each number appears once. */
export function unitReferenceFacts(unit: UnitKind, people: Faction | undefined, ctx: GuideRulesContext): UnitReferenceFacts {
  // Unique units always show their own people's numbers; standard units show the active player's numbers when in a game.
  const statsFaction = people ?? ctx.faction;
  const stats = statsFaction ? unitStatsFor(statsFaction, unit) : UNIT_STATS[unit];
  const baseCost = statsFaction ? effectiveUnitCost(statsFaction, unit) : stats.cost;
  const costUnit = statsFaction ? costYield(statsFaction) : 'Production';
  const cost = statsFaction ? costInFactionYield(statsFaction, baseCost) : baseCost;
  const materials = unitCosts(unit, ctx.industry);
  const cls = unitClass(unit);
  const era = unitEraTier(unit);
  const eraLabel = eraWords(eraName(era));
  const classLabel = cls ? CLASS_NAME[cls] : unit === 'Scout' ? 'Explorer' : 'Civilian';

  const tags: string[] = [];
  if (firesIndirect(unit)) tags.push('Indirect fire');
  if (builtInSiege(unit)) tags.push('Built-in Siege');
  if (hasUnlimitedAirRange(unit)) tags.push('Strikes anywhere');

  const reqTech = unitRequires(unit, ctx.industry);
  const requiresTech: UnitLink | null = reqTech && TECHNOLOGY_HISTORY[reqTech]
    ? { label: techName(reqTech, ctx.industry), sublabel: eraWords(eraName(TECH_ERA[reqTech])), section: 'history', heading: TECHNOLOGY_HISTORY[reqTech]!.title }
    : null;

  const materialLinks: UnitLink[] = materials
    .filter((c) => !!RESOURCE_HISTORY[c.kind])
    .map((c) => ({
      label: `${c.amount} ${c.kind}`,
      section: 'history',
      heading: RESOURCE_HISTORY[c.kind]!.title,
      icon: `resource-${c.kind.toLowerCase()}`,
    }));

  const upgradesFrom: UnitLink[] = UNIT_KINDS
    .filter((u) => UNIT_STATS[u].upgradesTo === unit && !!UNIT_HISTORY[u])
    .map((u) => ({
      label: UNIT_NAME[u],
      sublabel: eraWords(eraName(unitEraTier(u))),
      section: 'history',
      heading: UNIT_HISTORY[u]!.title,
      img: unitMidUrl(u),
    }));

  const nextUnit = stats.upgradesTo;
  const upgradesTo: UnitLink | null = nextUnit && UNIT_HISTORY[nextUnit]
    ? {
        label: UNIT_NAME[nextUnit],
        sublabel: eraWords(eraName(unitEraTier(nextUnit))),
        section: 'history',
        heading: UNIT_HISTORY[nextUnit]!.title,
        img: unitMidUrl(nextUnit),
      }
    : null;

  const replacements: UnitLink[] = people
    ? []
    : namedPieces
        .filter((p): p is typeof p & { item: { kind: 'Unit'; unit: UnitKind } } => p.item.kind === 'Unit' && p.item.unit === unit && p.item.unit === specialUnit(p.people))
        .map((p) => ({
          label: p.name,
          sublabel: FACTION_INFO[p.people].name,
          section: 'history',
          heading: p.article.title,
          img: unitMidUrl(p.item.unit, p.people),
        }));

  const replaces: UnitLink | null = people && UNIT_HISTORY[unit]
    ? { label: UNIT_NAME[unit], sublabel: 'Standard unit', section: 'history', heading: UNIT_HISTORY[unit]!.title, img: unitMidUrl(unit) }
    : null;

  const peopleLink: UnitLink | null = people && PEOPLE_HISTORY[people]
    ? { label: FACTION_INFO[people].name, sublabel: 'People', section: 'history', heading: PEOPLE_HISTORY[people]!.title }
    : null;

  // Build non-duplicate rules text (the stat block already displays strength, ranged, range, moves, cost and materials).
  const item = { kind: 'Unit', unit } as const;
  const unavailableNote = !people && ctx.faction && !availableToPlayer(ctx.faction, item, ctx.industry)
    ? 'Your people can’t train this unit.'
    : null;

  const formatUniqueEdge = (f: Faction): string => {
    const rawEdge = specialUnitEdge(f).replace(/^\d+ ranged · range \d+:\s*/, '');
    const edge = /^[A-Z](?=[a-z]| )/.test(rawEdge) ? rawEdge.charAt(0).toLowerCase() + rawEdge.slice(1) : rawEdge;
    const guideNote = specialUnitGuideNote(f);
    return guideNote ? `${edge}. ${guideNote}` : `${edge}.`;
  };
  const ownName = !people && ctx.faction ? itemName(item, ctx.faction) : null;
  const factionNote = people
    ? `Replaces the ${UNIT_NAME[unit]}: ${formatUniqueEdge(people)}`
    : ownName && ownName !== UNIT_NAME[unit] && ctx.faction
      ? `Your people train the ${ownName} instead${specialUnit(ctx.faction) === unit ? `: ${formatUniqueEdge(ctx.faction)}` : '.'}`
      : null;

  // Extract any city-building requirement (e.g. "Build or buy in a city with a working Factory.") without duplicating material amounts.
  const supply = unitSupplyLine(unit, ctx.industry, statsFaction, { canBuy: !ctx.noGold });
  const worksMatch = supply?.match(/Build(?: or buy)? in a city with [^.]+\./);
  const worksNote = worksMatch ? worksMatch[0] : null;

  // Derive lead copy from live `itemDescription` (stripping stats/tech already shown above) so unique units keep
  // their own rules (e.g. War Elephant has no city penalty; Gaesatae, Warak'aq, Tagmatic Soldier and Hoplite keep theirs).
  // For `uniquePieceText` entries (Tagmatic Soldier, Spartan Hoplite, Keshig), prepend the standard unit blurb so
  // core combat rules such as "+40% strength against mounted units" are never dropped.
  const rawDesc = itemDescription(item, statsFaction, ctx.industry);
  const withoutReplace = rawDesc.replace(/^[^:.]+ replaces [^:]+:\s*/, '');
  const isUniquePieceText = withoutReplace !== rawDesc;
  const strippedDesc = withoutReplace
    .replace(/^(?:\d+ (?:Production|Food), )?\d+ strength(?:, \d+ ranged · (?:strikes anywhere on the map|range \d+))?(?:, \d+ moves)?(?: \(\d+ (?:Production|Food)\))?\.\s*/, '')
    .replace(/^Needs [^.]+\.\s*/, '')
    .trim();
  const rawBlurb = isUniquePieceText
    ? [UNIT_STATS[unit].blurb, strippedDesc].filter(Boolean).join(' ')
    : (strippedDesc || UNIT_STATS[unit].blurb);
  const classExtra = cls && cls !== 'Air' && era >= 6 && !rawBlurb.includes(NO_CLASS_BONUS)
    ? ` ${NO_CLASS_BONUS}`
    : '';
  const blurb = `${rawBlurb}${classExtra}`;

  const ruleLinks: UnitLink[] = [];
  if (cls === 'Air') {
    ruleLinks.push({ label: 'Aircraft (Machine Age on)', section: 'combat', heading: 'Aircraft (Machine Age on)' });
  } else if (cls) {
    ruleLinks.push({ label: 'Three classes, one triangle', section: 'combat', heading: 'Three classes, one triangle' });
  }
  if (builtInSiege(unit) || cls === 'Melee') {
    ruleLinks.push({ label: 'Walls levels', section: 'combat', heading: 'Walls levels' });
  }
  if (stats.military && unit !== 'Scout') {
    ruleLinks.push({ label: 'Veterans', section: 'combat', heading: 'Veterans' });
  }

  return {
    cost,
    costUnit,
    materials,
    strength: stats.strength,
    ranged: stats.ranged,
    range: stats.range,
    unlimitedRange: hasUnlimitedAirRange(unit),
    moves: cls === 'Air' ? null : stats.moves,
    eraLabel,
    classLabel,
    tags,
    blurb,
    worksNote,
    unavailableNote,
    factionNote,
    requiresTech,
    materialLinks,
    upgradesFrom,
    upgradesTo,
    replacements,
    replaces,
    peopleLink,
    ruleLinks,
  };
}

/** Group entries by era tier (0..8) in chronological order. */
export function groupByEra<T extends { eraTier: number }>(entries: readonly T[]): { era: number; label: string; items: T[] }[] {
  const byEra = new Map<number, T[]>();
  for (const e of entries) {
    const list = byEra.get(e.eraTier) ?? [];
    list.push(e);
    byEra.set(e.eraTier, list);
  }
  return [...byEra.entries()]
    .sort(([a], [b]) => a - b)
    .map(([era, items]) => ({ era, label: eraWords(ERA_NAMES[era] ?? eraName(era)), items }));
}
