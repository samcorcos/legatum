// Map resources (G11 increment 1): display data exported from crates/core/src/resources.rs by
// crates/ai/tests/ui_rules.rs, plus the words the UI uses for them. The core is authoritative.
import { IMPROVEMENT_INFO, RULES, TECH_NAME, factionName, forgesName, isConscript, itemName, resourceRevealedBy, unitsMade } from './data';
import { RECIPES, WORKS_OF, buildingIndustryCosts, isIndustryMode, recipeMakes, recipeUses, unitIndustryCosts } from './industry';
import { improvementGain, improvementKindFor, improvementProductionBonusTech, improvementUpgradeYields } from './improvements';
import { PEOPLE_NAME, UNKNOWN_EMPIRE } from './empires';
import { SMALL_COST, amountOf, costText, freeStock } from './stockpile';
import { terrainYields } from './settlement';
import type { BuildingKind, Cost, DepositSize, Faction, Ground, ImprovementKind, ManufacturedGood, PlayerView, ProductionItem, Resource, ResourceClass, StockpileView, SupplyKind, TechId, Terrain, TileView, UnitKind, Yields } from './types';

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
/** Everything a stockpile, the world market and deals hold: the raw resources, then the goods made from them (core `SupplyKind::ALL`). */
export const MATERIALS: readonly SupplyKind[] = [...STRATEGIC_RESOURCES, 'Steel', 'Munitions', 'Machines', 'Microchips'];
/** Strategic resources begin in the Classical era; nothing in the Ancient era costs one. */
const ERA_RESOURCES = RULES.supply.eraResources as unknown as (Resource | null)[];
/** The resource an era's new units and key building use; the last era's for any later one. */
export const eraResource = (era0: number): Resource | null => ERA_RESOURCES[Math.max(0, Math.min(era0, ERA_RESOURCES.length - 1))];
const costs = (building: BuildingKind) => costText(buildingIndustryCosts(building))!.replace(' · ', ' and ');
/** Industry's works, as their tooltips, the command bar and the unit cards put them. */
const worksRule = (works: string, building: BuildingKind, made: ManufacturedGood) => `A ${works} costs ${costs(building)} to build. Each turn it turns ${recipeUses(made)} into ${recipeMakes(made)}.`;
export const STEEL_RULE = `${worksRule('Forge', 'Forge', 'Steel')} A Factory keeps making Steel until you start building a Haber–Bosch Plant.`;
export const MUNITIONS_RULE = worksRule('Munitions Works', 'MunitionsWorks', 'Munitions');
export const MICROCHIPS_RULE = worksRule('Chip Fab', 'ChipFab', 'Microchips');
export const MACHINES_RULE = worksRule('Factory', 'Factory', 'Machines');

export const RESOURCE_INFO = RULES.resources as unknown as Record<Resource, ResourceInfo>;
/** Deposits a technology makes visible on the map. Bonus resources are already visible. */
export const revealedByTech = (tech: TechId, industry = false): Resource[] => STRATEGIC_RESOURCES.filter((r) => resourceRevealedBy(r, industry) === tech);
/** What an improved strategic deposit inside your borders gives each turn. */
export const SUPPLY_PER_MINE: number = RULES.supply.perMine;
/** What a full Medium deposit adds to a site's quality; bigger ones add more (core `resources::site_value`). */
export const DEPOSIT_SITE_VALUE: number = RULES.supply.depositSiteValue;
export const LOW_DEPOSIT_TURNS: number = RULES.supply.lowDepositTurns;
/** What each size of deposit holds at first. */
export const DEPOSIT_HOLDS = Object.fromEntries(RULES.supply.deposits.map((d) => [d.size, d.holds])) as Record<DepositSize, number>;
/** The part of a deposit still in the ground, 0 to 1. */
export const groundShare = (g: Ground): number => Math.min(1, g.left / DEPOSIT_HOLDS[g.size]);
/** Ten turns or less at `rate` a turn: the map and the lists turn it red (core `resources::LOW_DEPOSIT_TURNS`). */
export const runningLow = (g: Ground, rate = SUPPLY_PER_MINE): boolean => Math.ceil(g.left / rate) <= LOW_DEPOSIT_TURNS;
/** What leaves the ground a turn under a Mine of the viewer's; any other empire's counts as a plain Mine. */
export const digRate = (view: Pick<PlayerView, 'me' | 'research' | 'rule_experiments'>, r: Resource, owner: number | null | undefined): number =>
  owner === view.me ? depositSupply(r, undefined, view.research.known, isIndustryMode(view)) : SUPPLY_PER_MINE;
const UNIT_NEEDS = RULES.supply.unitNeeds as unknown as Partial<Record<UnitKind, Resource>>;
const BUILDING_NEEDS = RULES.supply.buildingNeeds as unknown as Partial<Record<BuildingKind, Resource>>;

/** Who needs each strategic resource, in the words a missing-resource alert uses ("your gunpowder units and Banks"). */
export const RESOURCE_USERS: Partial<Record<Resource, string>> = {
  Iron: 'your Classical and Medieval units, Forges and Universities',
  Niter: 'your gunpowder units and Banks',
  Coal: 'your Industrial units and Factories',
  Oil: 'your Machine Age, Electronic Age and Modern units, aircraft, Stock Exchanges and Research Labs',
  Silicon: 'your Future units',};

const INDUSTRY_RESOURCE_USERS: Partial<Record<Resource, string>> = {
  Iron: 'your Forges and Munitions Works',
  Niter: 'your Munitions Works and Fertilizer Works',
  Coal: 'your Forges and Factories',
  Oil: 'your tanks and aircraft',
  Silicon: 'your Chip Fabs',
};

/** Who needs a resource, in the viewer's faction's building names (rule-aware for Industry mode). */
export const resourceUsers = (resource: Resource, faction?: Faction | string, industry = false): string | undefined =>
  (industry ? INDUSTRY_RESOURCE_USERS[resource] : RESOURCE_USERS[resource])?.replace(/\bForges\b/, forgesName(faction as Faction | undefined));

export const isStrategic = (r: Resource): boolean => RESOURCE_INFO[r]?.class === 'Strategic';

/** The resource a unit costs in standard rules (Pikeman: Iron). */
const unitNeed = (u: UnitKind): Resource | null => UNIT_NEEDS[u] ?? null;

/** What a unit costs in materials (core `industry::unit_costs`). */
export function unitCosts(unit: UnitKind, industry: boolean): readonly Cost[] {
  if (industry) return unitIndustryCosts(unit);
  const need = unitNeed(unit);
  return need ? [{ kind: need as SupplyKind, amount: SMALL_COST }] : [];
}

/** "Your Forge is waiting for Coal: it uses 1 a turn", "2 of your 3 Forges are waiting for Coal: each uses 1 a turn", or null while all of them work. `stock` says what the queue keeps from them. */
export function waitingWorks(s: Pick<StockpileView, 'kind' | 'works'> | undefined, faction?: Faction, stock: readonly StockpileView[] = []): string | null {
  const w = s?.works, building = s && WORKS_OF[s.kind];
  if (!w?.waits_for || !building) return null;
  const waiting = w.standing - w.running, name = itemName({ kind: 'Building', building }, faction);
  const saved = stock.find((x) => x.kind === w.waits_for)?.saved ?? 0, uses = amountOf(RECIPES[s.kind as ManufacturedGood].uses, w.waits_for);
  const why = `${uses} a turn${saved ? `, and a queued build keeps ${saved}` : ''}`;
  if (w.standing === 1) return `Your ${name} is waiting for ${w.waits_for}: it uses ${why}`;
  const all = name.endsWith('Works') ? name : name.endsWith('y') ? `${name.slice(0, -1)}ies` : `${name}s`;
  return `${waiting} of your ${w.standing} ${all} ${waiting === 1 ? 'is' : 'are'} waiting for ${w.waits_for}: each uses ${why}`;
}

/** What an upgrade costs in materials: what the new unit costs beyond the old one (core `industry::upgrade_costs`). */
export function upgradeCosts(from: UnitKind, to: UnitKind, industry: boolean): Cost[] {
  const had = unitCosts(from, industry);
  return unitCosts(to, industry).map((c) => ({ ...c, amount: c.amount - amountOf(had, c.kind) })).filter((c) => c.amount > 0);
}

/** "Costs 10 Iron", or null; for a Conscript, what the two of one build cost. With `details`, a sentence, and where to make a unit that costs Machines. */
export function unitSupplyLine(unit: UnitKind, industry: boolean, faction: Faction | undefined, details?: { canBuy: boolean }): string | null {
  const units = isConscript({ kind: 'Unit', unit }, faction) ? RULES.conscriptsPerBuild : 1;
  const needs = unitCosts(unit, industry).map((c) => ({ ...c, amount: c.amount * units }));
  const cost = needText(needs);
  if (!cost || !details || !industry) return cost;
  return `${cost}.${amountOf(needs, 'Machines') ? ` ${details.canBuy ? 'Build or buy' : 'Build'} in a city with a working Factory.` : ''}`;
}

const FUSION_WAIVED = new Set<BuildingKind>(['Factory', 'StockExchange', 'ResearchLab']);

/** What a building costs in materials under Industry or Standard rules (core `industry::item_costs`). */
export function buildingMaterialCosts(building: BuildingKind, industry: boolean, known: readonly TechId[] = []): readonly Cost[] {
  if (industry) return buildingIndustryCosts(building);
  const need = FUSION_WAIVED.has(building) && known.includes('FusionPower') ? null : BUILDING_NEEDS[building] ?? null;
  return need ? [{ kind: need as SupplyKind, amount: SMALL_COST }] : [];
}

/** What a building costs in materials (core `industry::item_costs`). */
function buildingCosts(view: Pick<PlayerView, 'research' | 'industry' | 'rule_experiments'>, building: BuildingKind): readonly Cost[] {
  return buildingMaterialCosts(building, isIndustryMode(view), view.research?.known ?? []);
}

/** What a production item costs its city's owner (`faction`, or the viewer) in materials (core `industry::item_costs`). */
export function itemCosts(view: Pick<PlayerView, 'research' | 'industry' | 'rule_experiments'> & Partial<Pick<PlayerView, 'players' | 'me'>>, item: ProductionItem | null | undefined, faction?: Faction): readonly Cost[] {
  if (item?.kind === 'Unit') {
    const one = unitCosts(item.unit, isIndustryMode(view)), units = unitsMade(view, item, faction);
    return units === 1 ? one : one.map((c) => ({ ...c, amount: c.amount * units }));
  }
  return item?.kind === 'Building' ? buildingCosts(view, item.building) : [];
}

const YIELD_WORD: [keyof Yields, string][] = [
  ['food', 'Food'],
  ['production', 'Production'],
  ['gold', 'Gold'],
  ['science', 'Science'],
];

/** "Costs 10 Iron", "Costs 10 Microchips · 10 Munitions", or null. */
export const needText = (costs: readonly Cost[]): string | null => {
  const cost = costText(costs);
  return cost && `Costs ${cost}`;
};

/** "an Iron", "a Coal". */
export const withArticle = (name: string): string => `${/^(?!Uni)[AEIOU]/.test(name) ? 'an' : 'a'} ${name}`;

/** The improvement a deposit of this resource takes, named by the data ("Mine", "Oil Well"; core `improvements::kind_for`). */
const worksName = (r: Resource): string => IMPROVEMENT_INFO[improvementKindFor(r)].name;

/** The same with its article: "a Mine", "an Oil Well", or "Fishing Boats". */
export const aWorks = (r: Resource): string => {
  const name = worksName(r);
  return name.endsWith('s') ? name : withArticle(name);
};

/** What an improved deposit inside the borders gives a turn. Twice as much for Germany; 0 material for Mali (which receives Gold instead). */
export const supplyPerMine = (faction?: string): number => (faction === 'Mali' ? 0 : SUPPLY_PER_MINE * (faction === 'Germany' ? 2 : 1));
/** Gold paid per unit dug from a Malian strategic deposit (core `resources::deposit_gold_price`). */
const DEPOSIT_GOLD_PRICE = RULES.supply.depositGoldPrices as Partial<Record<Resource, number>>;
export const depositGoldPrice = (r: Resource): number => DEPOSIT_GOLD_PRICE[r] ?? 0;
/** Units dug per turn from a strategic deposit under a Mine/Well, independent of Mali's 0-material rule. */
export const mineDigRate = (r: Resource, known: readonly TechId[], industry: boolean, left = Infinity): number =>
  Math.min(left, SUPPLY_PER_MINE + (industry ? FASTER_DIGGING[r]?.filter((t) => known.includes(t)).length ?? 0 : 0));
/** Gold a Malian strategic deposit earns per turn once improved (scales with Steam Power / Electricity). */
export const maliDepositGold = (r: Resource, known: readonly TechId[], industry: boolean, left = Infinity): number =>
  mineDigRate(r, known, industry, left) * depositGoldPrice(r);
/** The same for one resource now, never more than the `left` in the ground: in Industry, each technology in core `resources::faster_digging` adds 1 to a Mine. */
export const depositSupply = (r: Resource, faction: string | undefined, known: readonly TechId[], industry: boolean, left = Infinity): number =>
  supplyPerMine(faction) / SUPPLY_PER_MINE * mineDigRate(r, known, industry, left);
const FASTER_DIGGING = RULES.industry.fasterDigging as unknown as Partial<Record<Resource, TechId[]>>;

/** The yield a resource's improvement adds, named: "Production" for Iron. */
export const bonusYieldName = (r: Resource): string => YIELD_WORD.filter(([k]) => RESOURCE_INFO[r].bonus[k]).map(([, w]) => w).join(' and ');

/** "Each Iron deposit inside your borders gives 1 Iron a turn once it has a Mine." (An Oil Well for Oil.) */
export const supplyRuleText = (r: Resource, faction: string | undefined, known: readonly TechId[], industry: boolean): string =>
  faction === 'Mali'
    ? `Mali extracts no ${RESOURCE_INFO[r].name} from deposits: each ${RESOURCE_INFO[r].name} deposit with ${aWorks(r)} pays +${maliDepositGold(r, known, industry)} Gold a turn instead. Buy ${RESOURCE_INFO[r].name} on the World Market or trade for it.`
    : `Each ${RESOURCE_INFO[r].name} deposit inside your borders gives ${depositSupply(r, faction, known, industry)} ${RESOURCE_INFO[r].name} a turn once it has ${aWorks(r)}.`;

/**
 * The tile card's benefits for a resource, one short line each: what it gives the tile's improvement
 * and, for strategic ones, what an improved deposit gives each turn and what costs it. Someone who only watches
 * (`watching`) reads the same lines without "your".
 */
export function resourceBenefitLines(r: Resource, known: readonly TechId[], faction?: string, watching = false, industry = false, left?: number): string[] {
  const info = RESOURCE_INFO[r];
  const gain = nileYields(faction, improvementGain(r, known));
  const bonus = YIELD_WORD.filter(([k]) => gain[k]).map(([k, word]) => `+${gain[k]} ${word}`).join(', ');
  const lines = bonus ? [`${bonus} with ${aWorks(r)}`] : info.class === 'Strategic' ? [] : [emptyBonusLine(r, faction, watching)];
  if (info.class === 'Strategic') {
    if (faction === 'Mali') {
      lines.push(`+${maliDepositGold(r, known, industry, left)} Gold a turn with ${aWorks(r)} (no ${info.name} extracted)`);
    } else {
      lines.push(`+${depositSupply(r, faction, known, industry, left)} ${info.name} a turn with ${aWorks(r)}`);
    }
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

/** The strategic resources you lack: revealed to you, none coming in and too little left for one more use. */
export function lackedResources(stockpiles: readonly StockpileView[] | undefined): Set<SupplyKind> {
  return new Set((stockpiles ?? []).filter((s) => s.revealed && s.income.total <= 0 && freeStock(s) < SMALL_COST).map((s) => s.kind));
}
