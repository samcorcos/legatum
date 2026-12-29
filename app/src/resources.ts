// Map resources (G11 increment 1): display data exported from crates/core/src/resources.rs by
// crates/ai/tests/ui_rules.rs, plus the words the UI uses for them. The core is authoritative.
import { IMPROVEMENT_INFO, RULES, TECH_NAME, factionName, forgesName, itemName, pluralUnit, resourceRevealedBy } from './data';
import { formatSupplyNeeds, isIndustryMode, unitDirectRawNeed, unitIndustrySupplyKinds, unitMachinesNeed, unitMunitionsNeed } from './industry';
import { improvementGain, improvementKindFor, improvementProductionBonusTech, improvementUpgradeYields } from './improvements';
import { empireIfMet, PEOPLE_NAME, UNKNOWN_EMPIRE } from './empires';
import { possessiveName } from './plural';
import { distance, hexAt } from './hex';
import { terrainYields } from './settlement';
import type { BuildingKind, Faction, Hex, ImprovementKind, PlayerView, ProductionItem, Resource, ResourceClass, SupplyView, TechId, Terrain, TileView, UnitKind, Yields } from './types';

export interface ResourceInfo {
  name: string;
  class: ResourceClass;
  terrains: Terrain[];
  bonus: Yields;
  revealedBy: TechId | null;
}

export const RESOURCES: Resource[] = ['Wheat', 'Cattle', 'Stone', 'Copper', 'Fish', 'Iron', 'Niter', 'Coal', 'Oil', 'Silicon'];
/** The strategic resources in era order (core `Resource::STRATEGIC`). */
export const STRATEGIC_RESOURCES = RULES.supply.strategic as unknown as Resource[];
/** Strategic resources begin in the Classical era; Ancient has no supply requirement. */
const ERA_RESOURCES = RULES.supply.eraResources as unknown as (Resource | null)[];
/** The resource an era's new units and key building use; the last era's for any later one. */
export const eraResource = (era0: number): Resource | null => ERA_RESOURCES[Math.max(0, Math.min(era0, ERA_RESOURCES.length - 1))];
/** Industry's three manufactured supplies, as their tooltips and the command bar put them. */
export const STEEL_RULE = 'Each working Forge turns 1 Iron into 1 Steel. A Factory keeps this unless diverted to a Haber–Bosch Plant, and spare Steel lets cities send Production by road.';
export const MUNITIONS_RULE = `Each Munitions Works supplies up to ${RULES.industry.munitionsPerWorks} units. It uses 1 Niter and 1 Coal per unit.`;
export const MACHINES_RULE = 'Each working Factory turns 1 Steel and 1 Oil into 1 Machines.';

export const RESOURCE_INFO = RULES.resources as unknown as Record<Resource, ResourceInfo>;
/** Deposits a technology makes visible on the map. Bonus resources are already visible. */
export const revealedByTech = (tech: TechId, industry = false): Resource[] => STRATEGIC_RESOURCES.filter((r) => resourceRevealedBy(r, industry) === tech);
/** Supply a known strategic deposit inside your borders gives, and what a Mine on it adds. */
export const SUPPLY_PER_DEPOSIT: number = RULES.supply.perDeposit;
export const SUPPLY_PER_MINE: number = RULES.supply.perMine;
/** Percent of base strength an unsupplied unit loses in every fight. */
export const UNSUPPLIED_STRENGTH_PERCENT: number = RULES.supply.unsuppliedStrengthPercent;
/** Strength lost by an unsupplied unit or aircraft (`core::resources::unsupplied_penalty`). */
export const unsuppliedPenalty = (base: number): number => Math.floor((base * UNSUPPLIED_STRENGTH_PERCENT) / 100);
export const STRATEGIC_SITE_VALUE: number = RULES.supply.strategicSiteValue;
const UNIT_NEEDS = RULES.supply.unitNeeds as unknown as Partial<Record<UnitKind, Resource>>;
const BUILDING_NEEDS = RULES.supply.buildingNeeds as unknown as Partial<Record<BuildingKind, Resource>>;

/** Who needs each strategic resource, in the words a missing-resource alert uses ("your gunpowder units and Banks"). */
export const RESOURCE_USERS: Partial<Record<Resource, string>> = {
  Iron: 'your Classical and Medieval units, Forges and Universities',
  Niter: 'your gunpowder units and Banks',
  Coal: 'your Industrial units and Factories',
  Oil: 'your Machine Age, World War and Modern units, aircraft, Stock Exchanges and Research Labs',
  Silicon: 'your Future units',};

const INDUSTRY_RESOURCE_USERS: Partial<Record<Resource, string>> = {
  Iron: 'your Forges (1 Iron → 1 Steel)',
  Niter: 'your Fertilizer Works and Munitions Works (1 Niter + 1 Coal → 1 Munitions)',
  Coal: 'your Munitions Works (1 Niter + 1 Coal → 1 Munitions)',
  Oil: 'your Factories (1 Steel + 1 Oil → 1 Machines)',
  Silicon: 'your Future drones, armour, and stealth aircraft',
};

/** Who needs a resource, in the viewer's faction's building names (rule-aware for Industry mode). */
export const resourceUsers = (resource: Resource, faction?: Faction | string, industry = false): string | undefined =>
  (industry ? INDUSTRY_RESOURCE_USERS[resource] : RESOURCE_USERS[resource])?.replace(/\bForges\b/, forgesName(faction as Faction | undefined));

/** Plain language for the units and key building newly using this resource in the current era (rule-aware for Industry mode). */
export function resourceUsersThisEra(resource: Resource, era: number, faction?: Faction | string, industry = false): string {
  const forges = forgesName(faction as Faction | undefined);
  if (industry) {
    if (resource === 'Iron') return `${forges} (1 Iron → 1 Steel)`;
    if (resource === 'Niter') return era === 3 ? 'Munitions Works (1 Niter + 1 Coal → 1 Munitions)' : 'Fertilizer Works and Munitions Works';
    if (resource === 'Coal') return 'Munitions Works (1 Niter + 1 Coal → 1 Munitions)';
    if (resource === 'Oil') return era === 5 ? 'Early Tanks and Biplanes (via Machines)'
      : era === 6 ? 'Tanks, Fighters and Bombers (via Machines)'
      : era === 7 ? 'Mechanised Infantry, Main Battle Tanks and Jets (via Machines)'
      : era === 8 ? 'Hunter-Killers, Autonomous Armour and Stealth aircraft (via Machines)'
      : 'Factories (1 Steel + 1 Oil → 1 Machines)';
    if (resource === ERA_RESOURCES[ERA_RESOURCES.length - 1]) return 'Combat Drones, Autonomous Armour and Stealth aircraft';
    return 'bonus Gold on a worked Copper tile';
  }
  if (resource === 'Iron') return era === 1
    ? `Phalangites, Composite Archers, Cataphracts, ${forges} and Siege`
    : era === 2 ? `Pikemen, Crossbowmen, Knights, Universities, ${forges} and Siege`
      : `${forges}, Universities, Siege and Iron units from earlier eras`;
  if (resource === 'Niter') return era === 3 ? 'Musketmen, Arquebusiers, Cuirassiers and Banks' : 'Banks and gunpowder units from earlier eras';
  if (resource === 'Coal') return era === 4 ? 'Riflemen, Field Cannons, Cavalry and Factories' : 'Factories and Industrial units from earlier eras';
  if (resource === 'Oil') return era === 5 ? 'Trench Infantry, Howitzers, Early Tanks, Biplanes and Stock Exchanges'
    : era === 6 ? 'Infantry, Artillery, Tanks, Fighters, Bombers, Stock Exchanges and Research Labs'
      : era === 7 ? 'Mechanised Infantry, Rocket Artillery, Main Battle Tanks, Jet Fighters, Jet Bombers, Stock Exchanges and Research Labs' : 'Stock Exchanges, Research Labs and Oil units from earlier eras';
  if (resource === ERA_RESOURCES[ERA_RESOURCES.length - 1]) return 'Hunter-Killers, Combat Drones, Autonomous Armour and Stealth aircraft';
  return 'bonus Gold on a worked Copper tile';
}

/** The building tiers that use supply, lowest era first (core `SUPPLY_TIERS`; also the order of `SupplyUser`). */
export const SUPPLY_TIERS: BuildingKind[] = (['Market', 'Forge', 'University', 'Bank', 'Factory', 'StockExchange', 'ResearchLab'] as BuildingKind[]).filter((b) => b in BUILDING_NEEDS);

export const isStrategic = (r: Resource): boolean => RESOURCE_INFO[r].class === 'Strategic';

/** The supply a unit uses while it exists in standard rules (Pikeman: Iron). */
export const unitNeed = (u: UnitKind): Resource | null => UNIT_NEEDS[u] ?? null;

/** The unit draws only the named supply. Its detailed card also traces how to make it. */
export function unitSupplyLine(unit: UnitKind, faction: Faction, industry: boolean, details?: { canBuy: boolean }): string | null {
  if (!industry) {
    const raw = unitNeed(unit);
    return raw && needText(raw);
  }
  const needs = unitIndustrySupplyKinds(unit);
  const uses = formatSupplyNeeds(needs);
  if (!uses || !details) return uses;
  if (needs.includes('Machines')) return `${uses}. ${details.canBuy ? 'Build or buy' : 'Build'} in a city with a working Factory, which combines 1 Steel and 1 Oil.`;
  if (needs.includes('Munitions')) return `${uses}. ${MUNITIONS_RULE}`;
  if (needs.includes('Steel')) return `${uses}. Each working ${itemName({ kind: 'Building', building: 'Forge' }, faction)} turns 1 Iron into 1 Steel.`;
  return uses;
}

/** Rule-aware direct raw strategic supply need (`core::resources::unit_need_in`). */
export const unitNeedIn = (u: UnitKind, industry = false): Resource | null =>
  industry ? unitDirectRawNeed(u) : unitNeed(u);

/** Whether `u` consumes raw `resource` directly or via Munitions/Machines (`core::resources::unit_uses_resource_in`). */
export const unitUsesResourceIn = (u: UnitKind, resource: Resource, industry = false): boolean => {
  if (!industry) return unitNeed(u) === resource;
  return unitDirectRawNeed(u) === resource
    || ((resource === 'Niter' || resource === 'Coal') && unitMunitionsNeed(u))
    || (resource === 'Oil' && unitMachinesNeed(u));
};

/** The primary raw supply a unit uses under the active rules (`core::resources::unit_need_in`). */
export const unitNeedFor = (view: Pick<PlayerView, 'industry' | 'rule_experiments'>, u: UnitKind): Resource | null =>
  unitNeedIn(u, isIndustryMode(view));

/** All raw strategic supplies a unit consumes under the active rules (`core::resources::unit_uses_resource_in`). */
export function unitNeedsFor(view: Pick<PlayerView, 'industry' | 'rule_experiments'>, u: UnitKind): Resource[] {
  const industry = isIndustryMode(view);
  if (!industry) {
    const primary = unitNeed(u);
    return primary ? [primary] : [];
  }
  if (unitMunitionsNeed(u)) return ['Niter', 'Coal'];
  const primary = unitDirectRawNeed(u);
  const out: Resource[] = primary ? [primary] : [];
  if (unitMachinesNeed(u) && primary !== 'Oil') out.push('Oil');
  return out;
}

const FUSION_WAIVED = new Set<BuildingKind>(['Factory', 'StockExchange', 'ResearchLab']);

/** The supply a building tier uses while it stands (core `resources::building_need_with_techs`: Industry limits direct building supply to Forge (Iron) and Fertilizer Works (Niter)). */
export function buildingNeedFor(view: Pick<PlayerView, 'research' | 'industry' | 'rule_experiments'>, building: BuildingKind): Resource | null {
  const hasFusion = !!view.research?.known?.includes('FusionPower');
  if (isIndustryMode(view)) {
    if (building === 'Forge') return 'Iron';
    if (building === 'FertilizerWorks') return 'Niter';
    return null;
  }
  return FUSION_WAIVED.has(building) && hasFusion ? null : BUILDING_NEEDS[building] ?? null;
}

/** The primary supply a production item adds when it exists (core `resources::item_need_in`). */
export const itemNeedFor = (view: Pick<PlayerView, 'research' | 'industry' | 'rule_experiments'>, item: ProductionItem | null | undefined): Resource | null => {
  if (!item) return null;
  if (item.kind === 'Unit') return unitNeedFor(view, item.unit);
  if (item.kind === 'Building') return buildingNeedFor(view, item.building);
  return null;
};

/** All strategic supplies a production item consumes under the active rules (core `resources::item_uses_resource_in`). */
export function itemNeedsFor(view: Pick<PlayerView, 'research' | 'industry' | 'rule_experiments'>, item: ProductionItem | null | undefined): Resource[] {
  if (!item) return [];
  if (item.kind === 'Unit') return unitNeedsFor(view, item.unit);
  if (item.kind === 'Building') {
    const need = buildingNeedFor(view, item.building);
    return need ? [need] : [];
  }
  return [];
}

const YIELD_WORD: [keyof Yields, string][] = [
  ['food', 'Food'],
  ['production', 'Production'],
  ['gold', 'Gold'],
  ['science', 'Science'],
];

/** "Uses 1 Iron" */
export const needText = (r: Resource): string => `Uses 1 ${RESOURCE_INFO[r].name}`;

/** "an Iron", "a Coal". */
export const withArticle = (name: string): string => `${/^[AEIOU]/.test(name) ? 'an' : 'a'} ${name}`;

/** The improvement a deposit of this resource takes, named by the data ("Mine", "Oil Well"; core `improvements::kind_for`). */
const worksName = (r: Resource): string => IMPROVEMENT_INFO[improvementKindFor(r)].name;

/** The same with its article: "a Mine", "an Oil Well", or "Fishing Boats". */
export const aWorks = (r: Resource): string => {
  const name = worksName(r);
  return name.endsWith('s') ? name : withArticle(name);
};

/**
 * The fix for a shortage, said the same way everywhere (core `fix_clause`): "Bring another Iron deposit
 * inside your borders, or build a Mine on one for +1 Iron" (an Oil Well for Oil). `any` says "another" (you already have one);
 * with none yet only the deposit is named, because a Mine adds supply only on one.
 */
export const supplyPerDeposit = (faction?: string): number => SUPPLY_PER_DEPOSIT * (faction === 'Germany' ? 2 : 1);
export const supplyPerMine = (faction?: string): number => SUPPLY_PER_MINE * (faction === 'Germany' ? 2 : 1);

export function fixClause(r: Resource, any: boolean, faction?: string): string {
  const name = RESOURCE_INFO[r].name;
  if (!any) return `Bring ${withArticle(name)} deposit inside your borders.`;
  return `Bring another ${name} deposit inside your borders, or build ${aWorks(r)} on one for +${supplyPerMine(faction)} ${name}.`;
}

/** Some deposit or import gives supply, even if a lease or a Levy then takes all of it. */
export const suppliesAny = (s: Pick<SupplyView, 'supplied'>): boolean => s.supplied.parts.some(([, v]) => v > 0);

/**
 * The turn a Levy in force stops taking this resource from the viewer, or null (core `levy_text`; the Levy
 * row in the supply table says the same turn). Only while the Levy takes some supply: a deposit's or an import's
 * row before the Levy's own negative row.
 */
export function levyUntil(view: Pick<PlayerView, 'players' | 'me'>, s: Pick<SupplyView, 'resource' | 'supplied'>): number | null {
  const levy = view.players.find((p) => p.id === view.me)?.levy;
  return levy && levy.resources.includes(s.resource) && suppliesAny(s) ? levy.until + 1 : null;
}

/** In place of the shortage fix while a Levy holds the supply: "The Levy takes all your Coal until turn 170." */
export const levyClause = (r: Resource, until: number): string => `The Levy takes all your ${RESOURCE_INFO[r].name} until turn ${until}.`;

/** How much of a supply is at work: everything that wants it, less what is idle. */
export const supplyAtWork = (s: SupplyView): number => s.used.total - (s.idle?.length ?? 0);

/** The yield a resource's improvement adds, named: "Production" for Iron. */
export const bonusYieldName = (r: Resource): string => YIELD_WORD.filter(([k]) => RESOURCE_INFO[r].bonus[k]).map(([, w]) => w).join(' and ');

/** "1 building or unit is idle", "3 buildings or units are idle". */
export const idleCountText = (n: number): string => (n === 1 ? '1 building or unit is idle' : `${n} buildings or units are idle`);

/** An idle building or unit named by the core's label ("Forge in Bern", "Pikeman"), with the tile that shows it. */
export interface IdleEntry { label: string; hex: Hex | null }

/**
 * Where each idle entry of a supply is. A building's label ends in its city ("Forge in Bern"); a unit's is its
 * name, so repeated labels take your idle units of that kind from the newest id down. Aircraft route to their
 * hangar city because they have no map tile.
 */
export function idleEntries(view: PlayerView, s: SupplyView): IdleEntry[] {
  const cities = view.cities.filter((c) => c.owner === view.me).sort((a, b) => b.name.length - a.name.length);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const units = view.units.filter((u) => u.owner === view.me && u.unsupplied === s.resource).sort((a, b) => b.id - a.id);
  const aircraft = (view.aircraft ?? []).filter((a) => a.owner === view.me && a.unsupplied === s.resource).sort((a, b) => b.id - a.id);
  const taken = new Set<number>();
  return (s.idle ?? []).map((label) => {
    const city = cities.find((c) => label.endsWith(` in ${c.name}`));
    if (city) return { label, hex: city.pos };
    const unit = units.find((u) => !taken.has(u.id) && itemName({ kind: 'Unit', unit: u.kind as UnitKind }, faction) === label);
    if (unit) taken.add(unit.id);
    const plane = aircraft.find((a) => !taken.has(a.id) && itemName({ kind: 'Unit', unit: a.kind }, faction) === label);
    if (plane) taken.add(plane.id);
    return { label, hex: unit?.pos ?? cities.find((c) => c.id === plane?.city)?.pos ?? null };
  });
}

/** Where a supply user is: a unit or aircraft to select, or a city (a building, a build in progress, a plane's hangar). */
export type SupplyTarget = { kind: 'unit' | 'air' | 'city'; id: number; hex: Hex };

/** One line of what uses a supply: "Musketmen" (3) or "Bank in Bern" (1), with each user to step through on the map. */
export interface UsedEntry { label: string; count: number; targets: SupplyTarget[]; /** How many of these are idle for lack of supply. */ idle?: number }

/**
 * The core's "needed" lines ("Bank in Bern": 1, "Musketman ×3": 3, "Spearman with Siege": 1) as the player reads
 * them ("Musketmen": 3), each with the buildings' city or the units it counts, so a click can show them one by one.
 * Units are matched by their name as the viewer's people call them, the same way the idle list is.
 */
export function usedEntries(view: PlayerView, s: SupplyView): UsedEntry[] {
  const industry = isIndustryMode(view);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const cities = view.cities.filter((c) => c.owner === view.me).sort((a, b) => b.name.length - a.name.length);
  const name = (kind: UnitKind) => itemName({ kind: 'Unit', unit: kind }, faction);
  const units = view.units.filter((u) => u.owner === view.me).sort((a, b) => a.id - b.id);
  const aircraft = (view.aircraft ?? []).filter((a) => a.owner === view.me).sort((a, b) => a.id - b.id);
  const taken = new Set<string>();
  const idleOf = (label: string) => (s.idle ?? []).filter((x) => x === label).length;
  return s.used.parts.map(([raw, count]) => {
    const city = cities.find((c) => raw.endsWith(` in ${c.name}`));
    if (city) return { label: raw, count, idle: idleOf(raw), targets: [{ kind: 'city', id: city.id, hex: city.pos }] };
    const base = raw.replace(/ ×\d+$/, '');
    const siege = base.endsWith(' with Siege');
    const unitName = siege ? base.slice(0, -' with Siege'.length) : base;
    const targets: SupplyTarget[] = [];
    // Idle units first, so Show on map finds the ones short of supply before the rest.
    const ordered = [...units].sort((a, b) => Number(b.unsupplied === s.resource) - Number(a.unsupplied === s.resource));
    for (const u of ordered) {
      if (targets.length >= count) break;
      const key = `${siege ? 's' : 'u'}${u.id}`;
      if (taken.has(key) || !!u.siege !== siege || name(u.kind as UnitKind) !== unitName) continue;
      if (!siege && !unitUsesResourceIn(u.kind as UnitKind, s.resource, industry)) continue;
      taken.add(key);
      targets.push({ kind: 'unit', id: u.id, hex: u.pos });
    }
    for (const a of siege ? [] : aircraft) {
      if (targets.length >= count) break;
      if (taken.has(`a${a.id}`) || name(a.kind) !== unitName) continue;
      if (!unitUsesResourceIn(a.kind, s.resource, industry)) continue;
      const hangar = view.cities.find((c) => c.id === a.city);
      if (!hangar) continue;
      taken.add(`a${a.id}`);
      targets.push({ kind: 'air', id: a.id, hex: hangar.pos });
    }
    return { label: `${count === 1 ? unitName : pluralUnit(unitName)}${siege ? ' with Siege' : ''}`, count, idle: idleOf(base.replace(/ ×\d+$/, '')), targets };
  });
}

/** A build in progress holding supply ("Bank in Bern"), with the city to show. */
export function heldEntries(view: PlayerView, s: SupplyView): UsedEntry[] {
  const cities = view.cities.filter((c) => c.owner === view.me).sort((a, b) => b.name.length - a.name.length);
  return (s.held ?? []).map((label) => {
    const city = cities.find((c) => label.endsWith(` in ${c.name}`));
    return { label, count: 1, targets: city ? [{ kind: 'city', id: city.id, hex: city.pos }] : [] };
  });
}

/** "Each deposit inside your borders supplies 2 Iron, 3 with a Mine." (3 with an Oil Well for Oil.) */
export const supplyRuleText = (r: Resource, faction?: string): string => `Each ${RESOURCE_INFO[r].name} deposit inside your borders supplies ${supplyPerDeposit(faction)} ${RESOURCE_INFO[r].name}, ${supplyPerDeposit(faction) + supplyPerMine(faction)} with ${aWorks(r)}.`;

/**
 * The tile card's benefits for a resource, one short line each: what it gives the tile's improvement
 * and, for strategic ones, the supply a deposit inside your borders gives and what uses it. Someone who only
 * watches (`watching`) reads the same lines without "your", with the
 * name of the empire that holds the tile (`holder`).
 */
export function resourceBenefitLines(r: Resource, known: readonly TechId[], faction?: string, watching = false, holder?: string, industry = false): string[] {
  const info = RESOURCE_INFO[r];
  const gain = nileYields(faction, improvementGain(r, known));
  const bonus = YIELD_WORD.filter(([k]) => gain[k]).map(([k, word]) => `+${gain[k]} ${word}`).join(', ');
  const lines = bonus ? [`${bonus} with ${aWorks(r)}`] : info.class === 'Strategic' ? [] : [emptyBonusLine(r, faction, watching)];
  if (info.class === 'Strategic') {
    lines.push(`Supplies ${supplyPerDeposit(faction)} ${info.name} inside ${!watching ? 'your' : holder ? possessiveName(holder) : 'an empire’s'} borders, ${supplyPerDeposit(faction) + supplyPerMine(faction)} with ${aWorks(r)}`);
    // What the resource is for, so a first-time player can tell Niter from Coal by the card alone.
    const users = resourceUsers(r, faction, industry);
    if (users) lines.push(`Used by ${watching ? users.replace(/^your /, '') : users}`);
  }
  return lines;
}

/** Why a resource gives this faction nothing to build: Egypt has no Production, the Inca use no Gold (core `improvements::gives_nothing`). */
function emptyBonusLine(r: Resource, faction?: string, watching = false): string {
  // Steam Power gives every Mine +1 Production, so a Copper Mine is worth building for the Inca from then on.
  if (faction === 'Inca') return r === 'Copper' ? `Nothing to build here until ${TECH_NAME.SteamPower}: the Inca use no Gold` : 'Nothing to build here: the Inca use no Gold';
  return `Nothing to build here: ${watching ? 'Egypt has' : 'you have'} no Production`;
}

/** "Coal: revealed by Machine Tools" for strategic resources the viewer can't see yet. */
export const revealHint = (r: Resource, tech: TechId | null | undefined): string =>
  `${RESOURCE_INFO[r].name}: revealed by ${tech ? TECH_NAME[tech] : 'no technology'}`;

const ZERO: Yields = { food: 0, production: 0, gold: 0, science: 0 };

/** A resource's worked-tile bonus (the view only lists resources the viewer knows). */
const resourceBonus = (r: Resource | null | undefined): Yields => (r ? RESOURCE_INFO[r].bonus : ZERO);

/** An improved resource's bonus, with the upgrade's extra yield and a technology's +1 Production (Steam Power on Mines, Horsemanship on Pastures) when applicable. */
function improvedTileBonus(r: Resource, upgraded: boolean, railways = false): Yields {
  const b = resourceBonus(r), up = upgraded ? improvementUpgradeYields(r) : ZERO;
  const rails = railways && improvementProductionBonusTech(r) ? 1 : 0;
  return { food: b.food + up.food, production: b.production + up.production + rails, gold: b.gold + up.gold, science: b.science + up.science };
}

/** An improved non-resource terrain tile's bonus (+1 in all cases, rules 87). */
/** Whether an improvement can give a people nothing at all: Egypt has no Production, the Inca no Gold (core `gives_nothing_for`). */
export function improvementUseless(faction: Faction, kind: ImprovementKind): boolean {
  const on = RESOURCES.filter((r) => improvementKindFor(r) === kind);
  return !on.some(isStrategic) && [improvedTerrainBonus(kind, false), ...on.flatMap((r) => [improvedTileBonus(r, false), improvedTileBonus(r, true)])]
    .every((y) => Object.values(nileYields(faction, y)).every((n) => !n));
}

export function improvedTerrainBonus(kind: ImprovementKind, upgraded: boolean, _railways = false): Yields {
  const info = IMPROVEMENT_INFO[kind];
  const b = info.terrainBaseYields, up = upgraded ? info.terrainUpgradeYields : ZERO;
  return { food: b.food + up.food, production: b.production + up.production, gold: b.gold + up.gold, science: b.science + up.science };
}

/**
 * Faction-adjusted terrain plus any unpillaged improvement bonus: what a citizen working this tile earns.
 * The Yields overlay and the tile card both read this, so the glance and the detail agree. For Egypt
 * that is the Nile's +50% Food and no Production.
 */
export function tileYields(faction: Faction, tile: Pick<TileView, 'terrain' | 'resource' | 'improvement' | 'landmark' | 'river'>): Yields {
  if (tile.landmark) return { food: 0, production: 0, gold: 0, science: 0 };
  if (!tile.terrain) return ZERO;
  // An improvement yields its bonus once built and not pillaged (plus upgrade and Steam Power on Mines).
  const t = terrainYields(faction, tile.terrain);
  const riverFood = tile.river && tile.terrain !== 'Ocean' && tile.terrain !== 'Coast' && tile.terrain !== 'Mountains' ? 1 : 0;
  const imp = tile.improvement;
  const b = !imp || imp.pillaged
    ? ZERO
    : tile.resource && imp.kind === improvementKindFor(tile.resource)
      ? improvedTileBonus(tile.resource, !!imp.upgraded, !!imp.railways)
      : improvedTerrainBonus(imp.kind, !!imp.upgraded, !!imp.railways);
  return nileYields(faction, { food: t.food + riverFood + b.food + (imp?.fertilizer_food ?? 0), production: t.production + b.production, gold: t.gold + b.gold, science: t.science + b.science });
}

/** The Nile (core `economy::nile`) and Inca Mit'a (core `economy::mita_city`): Egypt has no Production (+50% Food); Inca has no Gold (+25% Production). */
export function nileYields(faction: Faction | string | undefined, y: Yields): Yields {
  if (faction === 'Egypt') return { ...y, food: Math.floor((y.food * RULES.egyptNileFoodPercent) / 100), production: 0 };
  if (faction === 'Inca') return { ...y, production: y.production + Math.floor((y.production * RULES.incaMitaProductionPercent) / 100), gold: 0 };
  return y;
}

/** What the viewer has seen of a resource's deposits that it could still take: held by another empire, or nobody's. */
export interface DepositSurvey {
  /** The other empires holding one, by name, in seat order. */
  empires: string[];
  /** How many deposits those empires hold. */
  held: number;
  unclaimed: number;
  /** The nearest unclaimed deposit to your nearest city (else unit), with the nearest of either kind for "Show on map". */
  nearestUnclaimed: Hex | null;
  nearest: Hex | null;
}

/** Where the deposits of a resource the viewer has seen lie. Your own team's deposits are not counted: they already supply you. */
export function depositHolders(view: Pick<PlayerView, 'tiles' | 'players' | 'me' | 'width' | 'team' | 'diplomacy'> & Partial<Pick<PlayerView, 'cities' | 'units'>>, resource: Resource): DepositSurvey {
  const team = view.players.find((p) => p.id === view.me)?.team;
  const origins: Hex[] = [...(view.cities ?? []).filter((c) => c.owner === view.me).map((c) => c.pos), ...(view.cities?.some((c) => c.owner === view.me) ? [] : (view.units ?? []).filter((u) => u.owner === view.me).map((u) => u.pos))];
  const away = (h: Hex) => (origins.length ? Math.min(...origins.map((o) => distance(o, h))) : 0);
  const holders = new Set<number>();
  let held = 0, unclaimed = 0;
  let nearest: Hex | null = null, nearestUnclaimed: Hex | null = null;
  view.tiles.forEach((t, i) => {
    if (t.resource !== resource || !t.explored) return;
    const hex = hexAt(i, view.width);
    if (t.owner === null) {
      unclaimed++;
      if (!nearestUnclaimed || away(hex) < away(nearestUnclaimed)) nearestUnclaimed = hex;
    } else if (t.owner !== view.me && view.players.find((p) => p.id === t.owner)?.team !== team) {
      held++; holders.add(t.owner);
    } else return;
    if (!nearest || away(hex) < away(nearest)) nearest = hex;
  });
  return { empires: [...holders].sort((a, b) => a - b).map((id) => empireIfMet(view, id)), held, unclaimed, nearestUnclaimed, nearest };
}

const PEOPLES = new Set(Object.values(PEOPLE_NAME));
const EMPIRES = new Set((Object.keys(PEOPLE_NAME) as Faction[]).map(factionName));
/** An empire named in a sentence: peoples take "the" (the Mongols, the Celts), countries and cities do not (Switzerland, Athens).
 * A team of two, "Mongols & Rome", reads "the Mongols and Rome". */
export function withThe(name: string): string {
  const team = name.split(' & ');
  if (team.length > 1 && team.every((n) => EMPIRES.has(n.split(' · ')[0]))) return listEmpires(team);
  return PEOPLES.has(name.split(' · ')[0]) ? `the ${name}` : name;
}

/** "Switzerland holds", "The Mongols hold", "Byzantium and the Celts hold": who holds something, in a sentence. */
export function empireHolds(names: readonly string[]): string {
  const known = names.filter((name) => name !== UNKNOWN_EMPIRE);
  const hidden = names.length - known.length;
  const list = listEmpires(hidden > 1 ? [...known, `${hidden} unknown empires`] : names);
  const plural = names.length > 1 || PEOPLES.has(names[0].split(' · ')[0]);
  return `${list.replace(/^./, (c) => c.toUpperCase())} ${plural ? 'hold' : 'holds'}`;
}

/** "the Mongols", "the Mongols and Switzerland", "the Mongols, the Celts and Sparta": empires in a sentence. */
export function listEmpires(names: readonly string[]): string {
  const named = names.map(withThe);
  return named.length < 2 ? named.join('') : `${named.slice(0, -1).join(', ')} and ${named[named.length - 1]}`;
}

/** The strategic resources you lack: revealed to you and none supplied, or some of what needs it idle for want of it. */
export function lackedResources(supply: readonly SupplyView[] | undefined): Set<Resource> {
  return new Set((supply ?? []).filter((s) => s.revealed && (s.supplied.total === 0 || (s.idle?.length ?? 0) > 0)).map((s) => s.resource));
}
