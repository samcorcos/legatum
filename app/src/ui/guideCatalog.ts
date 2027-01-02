import {
  BUILDING_KINDS,
  BUILDING_NAME,
  BUILDING_STATS,
  CLASS_NAME,
  ERA_NAMES,
  FACTIONS,
  FACTION_INFO,
  GREAT_WORKS,
  IMPROVEMENT_INFO,
  NO_CLASS_BONUS,
  RULES,
  TECH_ERA,
  UNIT_KINDS,
  UNIT_NAME,
  UNIT_STATS,
  availableToPlayer,
  buildingCardStats,
  buildingMinPopulation,
  buildingRequires,
  builtInSiege,
  costInFactionYield,
  costYield,
  effectiveUnitCost,
  eraName,
  eraWords,
  factionExcludedBuilding,
  factionItemName,
  firesIndirect,
  greatWorkRequirement,
  hasUnlimitedAirRange,
  isGreatWork,
  isProductionBuilding,
  itemDescription,
  itemName,
  resourceRevealedBy,
  specialUnit,
  specialUnitEdge,
  specialUnitGuideNote,
  techCardEffectsFor,
  techHasBenefit,
  techName,
  treeTechs,
  unitClass,
  unitEraTier,
  unitRequires,
  unitStatsFor,
} from '../data';
import { BUILDING_HISTORY, buildingsWithHistory } from '../buildingHistory';
import { cityHistory, namedPieces, peopleReading } from '../historyLookup';
import { improvementKindFor } from '../improvements';
import {
  INDUSTRY_UNITS_BY_ERA,
  RECIPES,
  WORKS_OF,
  costRange,
  isEgyptStrippedBuilding,
} from '../industry';
import { PEOPLE_HISTORY } from '../peopleHistory';
import { RESOURCE_HISTORY } from '../resourceHistory';
import {
  MATERIALS,
  RESOURCE_INFO,
  buildingMaterialCosts,
  depositSupply,
  isStrategic,
  maliDepositGold,
  revealedByTech,
  unitCosts,
  unitSupplyLine,
} from '../resources';
import { TECHNOLOGY_HISTORY } from '../technologyHistory';
import { UNIT_HISTORY } from '../unitHistory';
import { buildingArtSlug, itemArtUrl, slugUrl } from '../unlockArt';
import { unitMidUrl, unitMiniatureUrl } from '../unitArt';
import { worldWonderHistory, type HistoryReading } from '../wonderHistory';
import type { BuildingKind, Cost, Faction, ManufacturedGood, Resource, SupplyKind, TechId, UnitKind, Yields } from '../types';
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

export const TECH_ERA_FILTERS: { id: string; label: string }[] = [
  { id: 'all', label: 'All' },
  ...ERA_NAMES.map((name, i) => ({ id: String(i), label: name.replace(/ Age$/, '') })),
];

export function buildingTypeFilters(industry: boolean): { id: string; label: string }[] {
  return [
    { id: 'all', label: 'All' },
    { id: 'Economy', label: 'Economy' },
    { id: 'Military', label: 'Military' },
    ...(industry ? [{ id: 'Industry', label: 'Industry' }] : []),
    { id: 'Unique', label: 'Unique' },
  ];
}

const INDUSTRY_BUILDINGS = new Set<BuildingKind>([
  'Workshop', 'Forge', 'Factory', 'MunitionsWorks', 'ChipFab', 'HaberBoschPlant', 'FertilizerWorks',
]);
const MILITARY_BUILDINGS = new Set<BuildingKind>(['Walls', 'AirDefence', 'Agoge']);

export function matchesBuildingFilter(entry: Extract<ReferenceEntry, { kind: 'building' }>, filter: string, industry: boolean): boolean {
  if (filter === 'all') return true;
  if (filter === 'Unique') return !!entry.people || entry.building === 'Agoge';
  if (entry.people) return false;
  if (filter === 'Military') return MILITARY_BUILDINGS.has(entry.building);
  if (filter === 'Industry') return industry && INDUSTRY_BUILDINGS.has(entry.building);
  if (filter === 'Economy') return !MILITARY_BUILDINGS.has(entry.building) && !(industry && INDUSTRY_BUILDINGS.has(entry.building));
  return true;
}

const normalizeKey = (s: string) => s.toLowerCase().replace(/\s+/g, ' ').trim();

/** Live Science cost of a technology under Industry or Standard rules (matches core `eras::tech_def`). */
export function techScienceCost(tech: TechId, industry: boolean): number | undefined {
  const ind = RULES.industry.techs as Partial<Record<TechId, { cost: number }>>;
  const base = RULES.techs as Partial<Record<TechId, { cost: number }>>;
  return ((industry ? ind[tech] : undefined) ?? base[tech])?.cost;
}

/** Live prerequisite technologies for `tech` under Industry or Standard rules. */
export function techPrerequisites(tech: TechId, industry: boolean): readonly TechId[] {
  const ind = RULES.industry.techs as Partial<Record<TechId, { prerequisites?: TechId[] }>>;
  const base = RULES.techs as Partial<Record<TechId, { prerequisites?: TechId[] }>>;
  const active = new Set(treeTechs(industry));
  const list = (industry ? ind[tech]?.prerequisites : undefined) ?? base[tech]?.prerequisites ?? [];
  return list.filter((p) => active.has(p));
}

function buildingEraTier(building: BuildingKind, industry: boolean): number {
  const req = (industry && (RULES.industry.requires as Partial<Record<BuildingKind, TechId>>)[building])
    || (RULES.buildingStats as Record<BuildingKind, { requires: TechId | null }>)[building]?.requires;
  return req ? TECH_ERA[req] : 0;
}

/** Era tier (0..8) of a resource or Industry good, derived from its live revealing technology or producing building. */
export function resourceEraTier(kind: SupplyKind, industry: boolean): number {
  if ((RULES.supply.strategic as readonly string[]).includes(kind)) {
    const tech = resourceRevealedBy(kind as Resource, industry);
    return tech ? TECH_ERA[tech] : 0;
  }
  const works = WORKS_OF[kind];
  return works ? buildingEraTier(works, industry) : 0;
}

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
    out.push({ kind: 'resource', id: article.title, resource: kind, name: label, eraTier: resourceEraTier(kind, ctx.industry), article });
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

export interface ReferenceLink {
  label: string;
  sublabel?: string;
  section: GuideSection;
  /** Omit when the target has no Reference entry yet (e.g. Standard-only technologies); renders as a plain chip. */
  heading?: string;
  img?: string | null;
  icon?: string;
}

function techLinkFor(tech: TechId, industry: boolean): ReferenceLink {
  return {
    label: techName(tech, industry),
    sublabel: eraWords(eraName(TECH_ERA[tech])),
    section: 'history',
    heading: TECHNOLOGY_HISTORY[tech]?.title,
  };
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
  requiresTech: ReferenceLink | null;
  materialLinks: ReferenceLink[];
  upgradesFrom: ReferenceLink[];
  upgradesTo: ReferenceLink | null;
  replacements: ReferenceLink[];
  replaces: ReferenceLink | null;
  peopleLink: ReferenceLink | null;
  ruleLinks: ReferenceLink[];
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
  const requiresTech: ReferenceLink | null = reqTech ? techLinkFor(reqTech, ctx.industry) : null;

  const materialLinks: ReferenceLink[] = materials
    .filter((c) => !!RESOURCE_HISTORY[c.kind])
    .map((c) => ({
      label: `${c.amount} ${c.kind}`,
      section: 'history',
      heading: RESOURCE_HISTORY[c.kind]!.title,
      icon: `resource-${c.kind.toLowerCase()}`,
    }));

  const upgradesFrom: ReferenceLink[] = UNIT_KINDS
    .filter((u) => UNIT_STATS[u].upgradesTo === unit && !!UNIT_HISTORY[u])
    .map((u) => ({
      label: UNIT_NAME[u],
      sublabel: eraWords(eraName(unitEraTier(u))),
      section: 'history',
      heading: UNIT_HISTORY[u]!.title,
      img: unitMidUrl(u),
    }));

  const nextUnit = stats.upgradesTo;
  const upgradesTo: ReferenceLink | null = nextUnit && UNIT_HISTORY[nextUnit]
    ? {
        label: UNIT_NAME[nextUnit],
        sublabel: eraWords(eraName(unitEraTier(nextUnit))),
        section: 'history',
        heading: UNIT_HISTORY[nextUnit]!.title,
        img: unitMidUrl(nextUnit),
      }
    : null;

  const replacements: ReferenceLink[] = people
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

  const replaces: ReferenceLink | null = people && UNIT_HISTORY[unit]
    ? { label: UNIT_NAME[unit], sublabel: 'Standard unit', section: 'history', heading: UNIT_HISTORY[unit]!.title, img: unitMidUrl(unit) }
    : null;

  const peopleLink: ReferenceLink | null = people && PEOPLE_HISTORY[people]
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

  const ruleLinks: ReferenceLink[] = [];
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

function unitLinkFor(unit: UnitKind, faction: Faction | undefined, sublabel?: string): ReferenceLink | null {
  const uniquePiece = faction && unit === specialUnit(faction)
    ? namedPieces.find((p) => p.people === faction && p.item.kind === 'Unit' && p.item.unit === unit)
    : undefined;
  if (uniquePiece) {
    return {
      label: uniquePiece.name,
      sublabel: sublabel ?? FACTION_INFO[faction!].name,
      section: 'history',
      heading: uniquePiece.article.title,
      img: unitMidUrl(unit, faction),
    };
  }
  const article = UNIT_HISTORY[unit];
  if (!article) return null;
  const cls = unitClass(unit);
  return {
    label: UNIT_NAME[unit],
    sublabel: sublabel ?? (cls ? CLASS_NAME[cls] : unit === 'Scout' ? 'Explorer' : 'Civilian'),
    section: 'history',
    heading: article.title,
    img: unitMidUrl(unit),
  };
}

function buildingLinkFor(building: BuildingKind, faction: Faction | undefined, sublabel?: string): ReferenceLink | null {
  if (isGreatWork(building)) {
    const article = worldWonderHistory(building);
    if (!article) return null;
    return {
      label: BUILDING_NAME[building],
      sublabel: sublabel ?? 'World wonder',
      section: 'history',
      heading: article.title,
      img: itemArtUrl({ kind: 'Building', building }, undefined, 128),
    };
  }
  const uniquePiece = faction
    ? namedPieces.find((p) => p.people === faction && p.item.kind === 'Building' && p.item.building === building)
    : undefined;
  if (uniquePiece) {
    return {
      label: uniquePiece.name,
      sublabel: sublabel ?? FACTION_INFO[faction!].name,
      section: 'history',
      heading: uniquePiece.article.title,
      img: slugUrl(buildingArtSlug(building, faction), 128) ?? itemArtUrl({ kind: 'Building', building }, faction, 128),
    };
  }
  const article = BUILDING_HISTORY[building];
  if (!article) return null;
  return {
    label: BUILDING_NAME[building],
    sublabel: sublabel ?? 'Building',
    section: 'history',
    heading: article.title,
    img: slugUrl(buildingArtSlug(building), 128) ?? itemArtUrl({ kind: 'Building', building }, undefined, 128),
  };
}

export interface TechReferenceFacts {
  eraLabel: string;
  cost: number | undefined;
  known: boolean;
  unavailableNote: string | null;
  effects: string[];
  prerequisites: ReferenceLink[];
  unlocks: ReferenceLink[];
  reveals: ReferenceLink[];
  leadsTo: ReferenceLink[];
  ruleLinks: ReferenceLink[];
}

/** Structured live facts and bidirectional links for a Technology entry. */
export function techReferenceFacts(tech: TechId, ctx: GuideRulesContext): TechReferenceFacts {
  const people = ctx.faction ?? 'Athens';
  const eraLabel = eraWords(eraName(TECH_ERA[tech]));
  const cost = techScienceCost(tech, ctx.industry);
  const known = ctx.inGame && ctx.known.includes(tech);
  const unavailableNote = ctx.faction && !techHasBenefit(ctx.faction, tech, ctx.industry)
    ? 'Your empire has no use for this technology, so you never research it.'
    : null;
  const effects = unavailableNote
    ? []
    : techCardEffectsFor(people, tech, ctx.industry).map((line) => (line.endsWith('.') ? line : `${line}.`));

  const prerequisites: ReferenceLink[] = techPrerequisites(tech, ctx.industry).map((p) => techLinkFor(p, ctx.industry));

  const leadsTo: ReferenceLink[] = treeTechs(ctx.industry)
    .filter((t) => techPrerequisites(t, ctx.industry).includes(tech))
    .map((t) => techLinkFor(t, ctx.industry));

  const unlocks: ReferenceLink[] = [];
  for (const building of BUILDING_KINDS) {
    if (building === 'UpgradeWalls' || isGreatWork(building)) continue;
    if (buildingRequires(building, ctx.industry) !== tech) continue;
    if (ctx.faction && !availableToPlayer(ctx.faction, { kind: 'Building', building }, ctx.industry)) continue;
    if (!ctx.faction) {
      const owners = FACTIONS.filter((f) => availableToPlayer(f, { kind: 'Building', building }, ctx.industry));
      if (owners.length === 1) {
        const exclusive = buildingLinkFor(building, undefined, FACTION_INFO[owners[0]!].name);
        if (exclusive) unlocks.push(exclusive);
        continue;
      }
    }
    const link = buildingLinkFor(building, ctx.faction);
    if (link) unlocks.push(link);
  }
  for (const wonder of GREAT_WORKS) {
    if (buildingRequires(wonder, ctx.industry) !== tech) continue;
    if (ctx.faction) {
      if (!availableToPlayer(ctx.faction, { kind: 'Building', building: wonder }, ctx.industry)) continue;
      const req = greatWorkRequirement(wonder);
      if (req && !availableToPlayer(ctx.faction, { kind: 'Building', building: req[0] }, ctx.industry)) continue;
    }
    const link = buildingLinkFor(wonder, undefined);
    if (link) unlocks.push(link);
  }
  for (const unit of UNIT_KINDS) {
    if (unitRequires(unit, ctx.industry) !== tech) continue;
    if (ctx.faction && !availableToPlayer(ctx.faction, { kind: 'Unit', unit }, ctx.industry)) continue;
    const link = unitLinkFor(unit, ctx.faction);
    if (link) unlocks.push(link);
  }

  const reveals: ReferenceLink[] = revealedByTech(tech, ctx.industry)
    .filter((r) => !!RESOURCE_HISTORY[r])
    .map((r) => ({
      label: RESOURCE_INFO[r].name,
      sublabel: 'Strategic resource',
      section: 'history',
      heading: RESOURCE_HISTORY[r]!.title,
      icon: `resource-${r.toLowerCase()}`,
    }));

  const ruleLinks: ReferenceLink[] = [
    { label: 'Research with a purpose', section: 'cities', heading: 'Research with a purpose' },
  ];

  return { eraLabel, cost, known, unavailableNote, effects, prerequisites, unlocks, reveals, leadsTo, ruleLinks };
}

export interface YieldStat {
  key: keyof Yields;
  label: string;
  amount: number;
}

const YIELD_ENTRIES: [keyof Yields, string][] = [
  ['food', 'Food'],
  ['production', 'Production'],
  ['gold', 'Gold'],
  ['science', 'Science'],
];

export interface BuildingRecipeLinks {
  uses: ReferenceLink[];
  makes: ReferenceLink;
  note?: string;
}

export interface BuildingReferenceFacts {
  eraLabel: string;
  kindLabel: string;
  isWonder: boolean;
  cost: number;
  costUnit: 'Food' | 'Production';
  materials: readonly Cost[];
  materialLinks: ReferenceLink[];
  yields: YieldStat[];
  cityStrength: number;
  minPopulation: number;
  blurb: string | null;
  unavailableNote: string | null;
  factionNote: string | null;
  recipe: BuildingRecipeLinks | null;
  requiresTech: ReferenceLink | null;
  requiresBuilding: ReferenceLink | null;
  upgradesFrom: ReferenceLink | null;
  upgradesTo: ReferenceLink | null;
  replaces: ReferenceLink | null;
  replacements: ReferenceLink[];
  peopleLink: ReferenceLink | null;
  ruleLinks: ReferenceLink[];
}

const WORKS_MADE: Partial<Record<BuildingKind, ManufacturedGood | 'Niter'>> = Object.fromEntries(
  (Object.entries(WORKS_OF) as [ManufacturedGood | 'Niter', BuildingKind][]).map(([good, b]) => [b, good]),
);

const isPlainYieldOnly = (text: string) => /^[+−-]?\d+\s+(?:Food|Production|Gold|Science)\.?$/i.test(text.trim());

/** Core `industry::INDUSTRY_FORGE_COST` (crates/core/src/industry.rs). */
const INDUSTRY_FORGE_COST = 180;

/** Live build cost of a building matching core `experiments::building_stats_for` and `economy::production_cost_for`. */
export function effectiveBuildingCost(building: BuildingKind, faction: Faction | undefined, industry: boolean): { cost: number; costUnit: 'Food' | 'Production' } {
  const stats = faction ? buildingCardStats(faction, building) : BUILDING_STATS[building];
  let baseCost = industry && building === 'Forge' ? INDUSTRY_FORGE_COST : stats.cost;
  if (faction === 'Sparta' && !stats.warBuilding) {
    baseCost = Math.floor((baseCost * 3 + 1) / 2);
  }
  const costUnit = faction ? costYield(faction) : 'Production';
  const cost = faction ? costInFactionYield(faction, baseCost) : baseCost;
  return { cost, costUnit };
}

/** Structured live stats, Industry recipes, and bidirectional cross-links for a Building or World Wonder entry. */
export function buildingReferenceFacts(building: BuildingKind, people: Faction | undefined, ctx: GuideRulesContext): BuildingReferenceFacts {
  const effectivePeople = people ?? (building === 'Agoge' ? 'Sparta' : undefined);
  const statsFaction = effectivePeople ?? ctx.faction;
  const stats = statsFaction ? buildingCardStats(statsFaction, building) : BUILDING_STATS[building];
  const egyptStripped = isEgyptStrippedBuilding(statsFaction, { kind: 'Building', building }, ctx.industry);
  const isWonder = isGreatWork(building);
  const eraLabel = eraWords(eraName(buildingEraTier(building, ctx.industry)));
  const kindLabel = isWonder ? 'World wonder' : 'Building';
  const { cost, costUnit } = effectiveBuildingCost(building, statsFaction, ctx.industry);
  const materials = buildingMaterialCosts(building, ctx.industry, ctx.known);
  const materialLinks: ReferenceLink[] = materials
    .filter((c) => !!RESOURCE_HISTORY[c.kind])
    .map((c) => ({
      label: `${c.amount} ${c.kind}`,
      section: 'history',
      heading: RESOURCE_HISTORY[c.kind]!.title,
      icon: `resource-${c.kind.toLowerCase()}`,
    }));

  const yields: YieldStat[] = egyptStripped
    ? []
    : YIELD_ENTRIES
        .filter(([k]) => !!stats.yields[k])
        .map(([key, label]) => ({ key, label, amount: stats.yields[key]! }));
  const cityStrength = stats.cityStrength;
  const minPopulation = buildingMinPopulation(building, ctx.industry);

  const item = { kind: 'Building', building } as const;
  const unavailableNote = !effectivePeople && ctx.faction && !availableToPlayer(ctx.faction, item, ctx.industry)
    ? `${factionExcludedBuilding(ctx.faction, building) ?? 'Your empire has no use for this building, so you never build it'}.`
    : null;

  const ownName = !effectivePeople && ctx.faction ? factionItemName(ctx.faction, building) : undefined;
  const factionNote = effectivePeople && building !== 'Agoge'
    ? `Replaces the ${BUILDING_NAME[building]}.`
    : ownName
      ? `Your people build the ${ownName} instead.`
      : null;

  let blurb: string | null = null;
  if (egyptStripped) {
    blurb = 'Gives Egypt no Production. Needed for Steel, Machines, tanks and aircraft.';
  } else if (isWonder) {
    blurb = 'Built for a mission and placed on a tile its city can work.';
  } else if (building === 'Walls') {
    const extra = effectivePeople === 'Rome'
      ? ' Upgrading a melee unit here restores 50 health.'
      : effectivePeople === 'Switzerland'
        ? ' Its city strength bonus scales with era.'
        : '';
    blurb = `Hits land on the Walls first; the city fires at enemies within 2 tiles.${extra}`;
  } else if (building === 'FertilizerWorks') {
    blurb = 'Each working, unpillaged Farm here (including Wheat Farms) adds +2 Food a turn. Requires a working Farm.';
  } else if (building === 'Roadworks' && effectivePeople === 'Inca') {
    blurb = `Roads link cities within ${RULES.tambosRange} tiles (${RULES.railwaysTambosRange} with Railways) for trade, cheaper technologies and shared Food. Friendly units resting here heal ${RULES.tambosHealBonus} more health.`;
  } else if (building === 'Roadworks') {
    const base = BUILDING_STATS.Roadworks.blurb.replace(/^\+\d+ Gold\.\s*/, '');
    blurb = statsFaction === 'Mongols'
      ? `${base} Each Mongol city linked by road to another earns +1 Gold.`
      : base;
  } else if (building === 'Market' && effectivePeople === 'India') {
    blurb = 'Halves corruption in this city. Only India can build the Imperial Diwan after every owned city has one.';
  } else if (building === 'University' && effectivePeople === 'Mali') {
    blurb = 'Adds +1 Science for each working strategic deposit on this city’s land, up to +3.';
  } else if (statsFaction === 'Germany' && isProductionBuilding(building)) {
    blurb = 'Each Production building in a German city costs 1 Food.';
  } else {
    const raw = BUILDING_STATS[building].blurb.trim();
    if (!isPlainYieldOnly(raw)) {
      const cleaned = raw.replace(/^\+\d+\s+(?:Food|Production|Gold|Science),\s*on top of /i, 'Stacks on top of ');
      blurb = cleaned.endsWith('.') ? cleaned : `${cleaned}.`;
    }
  }

  let recipe: BuildingRecipeLinks | null = null;
  const madeGood = ctx.industry ? WORKS_MADE[building] : undefined;
  if (madeGood && RESOURCE_HISTORY[madeGood]) {
    const r = RECIPES[madeGood];
    recipe = {
      uses: r.uses
        .filter((c) => !!RESOURCE_HISTORY[c.kind])
        .map((c) => ({
          label: `${c.amount} ${c.kind}`,
          section: 'history',
          heading: RESOURCE_HISTORY[c.kind]!.title,
          icon: `resource-${c.kind.toLowerCase()}`,
        })),
      makes: {
        label: `${r.makes} ${madeGood}`,
        section: 'history',
        heading: RESOURCE_HISTORY[madeGood]!.title,
        icon: `resource-${madeGood.toLowerCase()}`,
      },
      note: building === 'Factory'
        ? 'Also keeps making Steel until you start building a Haber–Bosch Plant.'
        : undefined,
    };
  }

  const reqTech = buildingRequires(building, ctx.industry);
  const requiresTech: ReferenceLink | null = reqTech ? techLinkFor(reqTech, ctx.industry) : null;

  const wonderReq = isWonder ? greatWorkRequirement(building) : null;
  const requiresBuilding: ReferenceLink | null = wonderReq
    ? buildingLinkFor(wonderReq[0], ctx.faction, wonderReq[1] === 1 ? 'In the same city' : `In ${wonderReq[1]} cities, this one included`)
    : building === 'HaberBoschPlant'
      ? buildingLinkFor('Factory', statsFaction, 'Working Factory in this city')
      : building === 'FertilizerWorks'
        ? buildingLinkFor('Mill', statsFaction, 'In the same city')
        : null;

  const upgradesFrom: ReferenceLink | null = stats.predecessor
    ? buildingLinkFor(stats.predecessor, statsFaction)
    : null;

  const successor = BUILDING_KINDS.find((b) => BUILDING_STATS[b].predecessor === building);
  const upgradesTo: ReferenceLink | null = successor ? buildingLinkFor(successor, statsFaction) : null;

  const replaces: ReferenceLink | null = effectivePeople && building !== 'Agoge' && BUILDING_HISTORY[building]
    ? buildingLinkFor(building, undefined, 'Standard building')
    : null;

  const replacements: ReferenceLink[] = effectivePeople || isWonder
    ? []
    : namedPieces
        .filter((p): p is typeof p & { item: { kind: 'Building'; building: BuildingKind } } => p.item.kind === 'Building' && p.item.building === building)
        .map((p) => ({
          label: p.name,
          sublabel: FACTION_INFO[p.people].name,
          section: 'history',
          heading: p.article.title,
          img: slugUrl(buildingArtSlug(p.item.building, p.people), 128) ?? itemArtUrl(p.item, p.people, 128),
        }));

  const peopleLink: ReferenceLink | null = effectivePeople && PEOPLE_HISTORY[effectivePeople]
    ? { label: FACTION_INFO[effectivePeople].name, sublabel: 'People', section: 'history', heading: PEOPLE_HISTORY[effectivePeople]!.title }
    : null;

  const ruleLinks: ReferenceLink[] = [];
  if (isWonder) {
    ruleLinks.push({ label: 'The victory race', section: 'victory', heading: 'The victory race' });
  } else if (building === 'Walls') {
    ruleLinks.push({ label: 'Walls levels', section: 'combat', heading: 'Walls levels' });
  } else if (building === 'AirDefence') {
    ruleLinks.push({ label: 'Aircraft (Machine Age on)', section: 'combat', heading: 'Aircraft (Machine Age on)' });
  } else if (recipe) {
    ruleLinks.push({ label: 'Steel, Munitions, Machines and Microchips', section: 'cities', heading: 'Steel, Munitions, Machines and Microchips' });
  } else {
    ruleLinks.push({ label: 'Growth and production', section: 'cities', heading: 'Growth and production' });
  }

  return {
    eraLabel,
    kindLabel,
    isWonder,
    cost,
    costUnit,
    materials,
    materialLinks,
    yields,
    cityStrength,
    minPopulation,
    blurb,
    unavailableNote,
    factionNote,
    recipe,
    requiresTech,
    requiresBuilding,
    upgradesFrom,
    upgradesTo,
    replaces,
    replacements,
    peopleLink,
    ruleLinks,
  };
}

export interface ResourceReferenceFacts {
  eraLabel: string;
  kindLabel: string;
  isRaw: boolean;
  extractionPerTurn: number | null;
  depositGoldPerTurn: number | null;
  improvementName: string | null;
  outputPerTurn: number | null;
  unitCostRange: string | null;
  lead: string;
  revealedBy: ReferenceLink | null;
  producedBy: ReferenceLink | null;
  recipeUses: ReferenceLink[];
  usedToMake: ReferenceLink[];
  usedByUnits: ReferenceLink[];
  usedByBuildings: ReferenceLink[];
  ruleLinks: ReferenceLink[];
}

/** Structured live facts, recipes and bidirectional links for a Strategic Resource or Industry Good entry. */
export function resourceReferenceFacts(kind: SupplyKind, ctx: GuideRulesContext): ResourceReferenceFacts {
  const isRaw = (RULES.supply.strategic as readonly string[]).includes(kind);
  const eraLabel = eraWords(eraName(resourceEraTier(kind, ctx.industry)));
  const kindLabel = isRaw ? 'Strategic resource' : 'Industry good';

  const extractionPerTurn = isRaw ? depositSupply(kind as Resource, ctx.faction, ctx.known, ctx.industry) : null;
  const depositGoldPerTurn = isRaw && ctx.faction === 'Mali' ? maliDepositGold(kind as Resource, ctx.known, ctx.industry) : null;
  const improvementName = isRaw ? IMPROVEMENT_INFO[improvementKindFor(kind as Resource)].name : null;
  const outputPerTurn = !isRaw ? RECIPES[kind as ManufacturedGood].makes : null;
  const unitCostRange = !isRaw ? costRange(kind as ManufacturedGood) : null;

  const producerBuilding = ctx.industry ? WORKS_OF[kind] : undefined;
  const producedBy = producerBuilding ? buildingLinkFor(producerBuilding, ctx.faction) : null;

  const usedByUnits: ReferenceLink[] = [];
  for (const unit of INDUSTRY_UNITS_BY_ERA) {
    if (ctx.faction && !availableToPlayer(ctx.faction, { kind: 'Unit', unit }, ctx.industry)) continue;
    const cost = unitCosts(unit, ctx.industry).find((c) => c.kind === kind);
    if (!cost) continue;
    const link = unitLinkFor(unit, ctx.faction, `${cost.amount}`);
    if (link) usedByUnits.push(link);
  }

  const usedByBuildings: ReferenceLink[] = [];
  for (const building of BUILDING_KINDS) {
    if (isGreatWork(building) || building === 'UpgradeWalls') continue;
    if (ctx.faction && !availableToPlayer(ctx.faction, { kind: 'Building', building }, ctx.industry)) continue;
    const cost = buildingMaterialCosts(building, ctx.industry, ctx.known).find((c) => c.kind === kind);
    if (!cost) continue;
    const link = buildingLinkFor(building, ctx.faction, `${cost.amount}`);
    if (link) usedByBuildings.push(link);
  }

  const fasterDigging = isRaw && ctx.industry
    ? ((RULES.industry.fasterDigging as Partial<Record<Resource, TechId[]>>)[kind as Resource]?.some((t) => ctx.known.includes(t)) ?? false)
    : false;
  const goodLead: Record<ManufacturedGood, string> = {
    Steel: `Made by a ${producedBy?.label ?? 'Forge'}. A Factory also keeps making Steel until you start building a Haber–Bosch Plant.`,
    Munitions: 'Made by a Munitions Works. Gunpowder units, artillery and bombers cost Munitions.',
    Machines: 'Made by a Factory. Tanks, Mechanised Infantry, Biplanes, Fighters, Bombers, Hunter-Killers and Chip Fabs cost Machines.',
    Microchips: 'Made by a Chip Fab. Rocket Artillery, jets, stealth aircraft, Combat Drones and Autonomous Armour cost Microchips.',
  };
  const lead = isRaw
    ? ctx.faction === 'Mali'
      ? `Malian strategic deposits pay Gold instead of ${kind}${fasterDigging ? ', boosted by your technologies' : ''}. Buy ${kind} on the World Market or trade for it.`
      : ctx.faction === 'Germany'
        ? 'German strategic deposits yield twice as much once improved inside your borders.'
        : fasterDigging
          ? 'Improved deposits inside your borders supply this resource each turn, boosted by your technologies.'
          : 'Improved deposits inside your borders supply this resource each turn.'
    : goodLead[kind as ManufacturedGood];

  const revealTech = isRaw ? resourceRevealedBy(kind as Resource, ctx.industry) : null;
  const revealedBy: ReferenceLink | null = revealTech ? techLinkFor(revealTech, ctx.industry) : null;

  const recipe = ctx.industry && kind in RECIPES ? RECIPES[kind as ManufacturedGood | 'Niter'] : null;
  const recipeUses: ReferenceLink[] = recipe
    ? recipe.uses
        .filter((c) => !!RESOURCE_HISTORY[c.kind])
        .map((c) => ({
          label: `${c.amount} ${c.kind}`,
          sublabel: 'per turn',
          section: 'history',
          heading: RESOURCE_HISTORY[c.kind]!.title,
          icon: `resource-${c.kind.toLowerCase()}`,
        }))
    : [];

  const usedToMake: ReferenceLink[] = ctx.industry
    ? (Object.entries(RECIPES) as [ManufacturedGood | 'Niter', { uses: Cost[]; makes: number }][])
        .filter(([, r]) => r.uses.some((u) => u.kind === kind))
        .filter(([made]) => !!RESOURCE_HISTORY[made])
        .map(([made, r]) => {
          const used = r.uses.find((u) => u.kind === kind)!.amount;
          return {
            label: made,
            sublabel: `${used} / turn`,
            section: 'history',
            heading: RESOURCE_HISTORY[made]!.title,
            icon: `resource-${made.toLowerCase()}`,
          };
        })
    : [];

  const ruleLinks: ReferenceLink[] = isRaw
    ? [{ label: 'Resources: strategic resources begin with Iron', section: 'cities', heading: 'Resources: strategic resources begin with Iron' }]
    : [{ label: 'Steel, Munitions, Machines and Microchips', section: 'cities', heading: 'Steel, Munitions, Machines and Microchips' }];

  return {
    eraLabel,
    kindLabel,
    isRaw,
    extractionPerTurn,
    depositGoldPerTurn,
    improvementName,
    outputPerTurn,
    unitCostRange,
    lead,
    revealedBy,
    producedBy,
    recipeUses,
    usedToMake,
    usedByUnits,
    usedByBuildings,
    ruleLinks,
  };
}

/** Compact live subline for a Building, Wonder or Resource card in the Reference directory. */
export function buildingCardSubline(building: BuildingKind, people: Faction | undefined, ctx: GuideRulesContext): string {
  const effectivePeople = people ?? (building === 'Agoge' ? 'Sparta' : undefined);
  const statsFaction = effectivePeople ?? ctx.faction;
  const egyptStripped = isEgyptStrippedBuilding(statsFaction, { kind: 'Building', building }, ctx.industry);
  const stats = statsFaction ? buildingCardStats(statsFaction, building) : BUILDING_STATS[building];
  const { cost, costUnit } = effectiveBuildingCost(building, statsFaction, ctx.industry);
  const firstYield = egyptStripped ? null : YIELD_ENTRIES.find(([k]) => !!stats.yields[k]);
  const benefit = firstYield
    ? `+${stats.yields[firstYield[0]]} ${firstYield[1]}`
    : stats.cityStrength > 0
      ? `+${stats.cityStrength} city strength`
      : null;
  if (effectivePeople) {
    return benefit ? `${FACTION_INFO[effectivePeople].name} · ${benefit}` : `${FACTION_INFO[effectivePeople].name} · ${cost} ${costUnit}`;
  }
  return benefit ? `${cost} ${costUnit} · ${benefit}` : `${cost} ${costUnit}`;
}

/** Compact live subline for a Resource or Industry Good card in the Reference directory. */
export function resourceCardSubline(kind: SupplyKind, ctx: GuideRulesContext): string {
  if ((RULES.supply.strategic as readonly string[]).includes(kind)) {
    if (ctx.faction === 'Mali') {
      return `Strategic · ${maliDepositGold(kind as Resource, ctx.known, ctx.industry)} Gold / turn`;
    }
    return `Strategic · ${depositSupply(kind as Resource, ctx.faction, ctx.known, ctx.industry)} / turn`;
  }
  return `Industry good · ${RECIPES[kind as ManufacturedGood].makes} / turn`;
}
