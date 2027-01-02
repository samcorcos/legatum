import { BUILDING_NAME, UNIT_NAME, industryProduct, isGreatWork, itemKey, itemName, pluralUnit, buildingIconName, techCardEffectsFor, unitIconName } from '../data';
import type { BuildingKind, Faction, ResearchView, TechId, TechUnlock, UnitKind } from '../types';
import { YIELD_KEYS, YIELD_LABEL, type YieldKey } from './yieldKeys';
import { buildingIndustryCosts, industryBuildingRecipe } from '../industry';
import { needText, revealedByTech, unitCosts, unitSupplyLine } from '../resources';
import { parseUpgradeDetail, parseUpgradeEffect } from './unlockCardModel';

const NAMED_ICONS: [string, string][] = [
  ...Object.entries(BUILDING_NAME).map(([kind, name]): [string, string] => [name, buildingIconName(kind as BuildingKind)]),
  ...Object.entries(UNIT_NAME).flatMap(([kind, name]): [string, string][] => [[name, unitIconName(kind as UnitKind)], [pluralUnit(name), unitIconName(kind as UnitKind)]]),
  ['Keshig', 'unit-keshig'], ['Keshigs', 'unit-keshig'],
];

/** An effect's glyph is the first building or unit its text names, else its yield, so a card
 * shows what changes (a Library, Scouts, cheaper tiles) rather than a generic mark. */
function effectIcon(label: string) {
  if (/^Stealth aircraft cost Silicon/.test(label)) return 'resource-silicon';
  if (/^Adds \d+ .*Iron\b/.test(label)) return 'resource-iron';
  // Siege lines name Walls levels: the glyph is Siege's own.
  if (/\bSiege\b/.test(label)) return 'ui-siege';
  const named = NAMED_ICONS.map(([name, icon]) => ({ at: label.search(new RegExp(`\\b${name}`)), name, icon }))
    .filter((m) => m.at >= 0)
    .sort((a, b) => a.at - b.at || b.name.length - a.name.length)[0];
  if (named) return named.icon;
  if (/ruin/i.test(label)) return 'ruin';
  const yieldKey = YIELD_KEYS.find((k) => label.includes(YIELD_LABEL[k]));
  if (yieldKey) return `yield-${yieldKey}`;
  if (/upkeep/i.test(label)) return 'yield-gold';
  return 'effect-insight';
}

export type TechCardUnlock = {
  label: string;
  /** `itemKey` of the building or unit; null for an effect. The "new" marks follow this key. */
  key: string | null;
  icon: string;
  kind: 'Unit' | 'Building' | 'Wonder' | 'Project' | 'Improvement' | 'Effect';
  /** What the unlock gives, shown under its name: building yields, or a unit's strength. */
  yields: [YieldKey, number][];
  strength: string | null;
  /** Upgrade path folded into a unit unlocked by this same technology. */
  upgradeFrom: string | null;
  /** Industry recipe and use, or the materials a unit costs. */
  supply?: string | null;
  /** What a unit row adds after its strength, taken from the card's own rule lines (reach, guard, intercept, the materials it costs). */
  notes: string[];
  /** The units a merged upgrade rule row sends to (empty for every other row). */
  upgrades: { from: UnitKind; to: UnitKind }[];
  /** The view's unlock forecast behind the entry (cost, buy and upgrade price); null for an effect.
   * Its item's painting comes from `unlockArt.ts` (`unlockEntryArt`), looked up in the UI so this
   * module stays importable outside Vite. */
  unlock: TechUnlock | null;
  /** A world wonder: it leads the card. */
  wonder: boolean;
  /** What a percentage would add with today's cities, in the engine's numbers; null once known and for every other row. */
  today?: string | null;
  /** The technology that gives it (the effect paintings are per technology). */
  tech: TechId;
};

/** Compact wording for places where an unlock is listed on one line. */
export const techUnlockSummary = (entry: TechCardUnlock) =>
  `${entry.label}${entry.upgradeFrom ? ` (from ${entry.upgradeFrom})` : ''}`;

/** The effects that are a share of what cities already make: "+10% Science in cities with a University". Egypt's Recursive AI
 * is a share of what each city is building, which no amount here counts, so it keeps its percentage. */
const PERCENT_EFFECT = /^\+\d+% (Science in cities with|Production in every city)/;

/** `income_change` added up: "+6 Science a turn with today's cities". */
export function todayText(research: ResearchView, tech: TechId): string | null {
  const option = research.catalog?.find((t) => t.tech === tech);
  if (!option || research.known.includes(tech)) return null;
  const sum = YIELD_KEYS.map((k) => [k, (option.income_change ?? []).reduce((n, c) => n + c.yields[k], 0)] as const).filter(([, n]) => n);
  if (!sum.length) return `No extra ${tech === 'ScientificMethod' ? 'Science' : 'Production'} with today’s cities`;
  return `${sum.map(([k, n]) => `${n > 0 ? '+' : '−'}${Math.abs(n)} ${YIELD_LABEL[k]}`).join(', ')} a turn with today’s cities`;
}

/** What `tech` gives this faction. The view's unlocks are already faction-accurate (core
 * `research::tech_unlocks`: replacements under their own names, nothing the faction can't use),
 * and the effects come from the generated card effects (core
 * `data::tech_card_effects_for`), so both clients render the same card. `industry`: an Industry game, whose materials differ. */
export function techCardUnlocks(research: ResearchView, tech: TechId, faction: Faction, industry = false): TechCardUnlock[] {
  const items = research.unlocks.filter((unlock) => unlock.tech === tech).map((unlock): TechCardUnlock => ({
    label: unlock.name,
    key: itemKey(unlock.item),
    icon: unlock.item.kind === 'Unit'
      ? unitIconName(unlock.item.unit, faction)
      : unlock.item.kind === 'Building'
        ? buildingIconName(unlock.item.building, faction)
        : 'yield-production',
    kind: unlock.item.kind,
    // The Nile: Egypt has no Production, so a building's or wonder's Production is not shown to it.
    yields: YIELD_KEYS.filter((k) => unlock.yields[k] && !(k === 'production' && faction === 'Egypt') && !(k === 'gold' && faction === 'Inca')).map((k) => [k, unlock.yields[k]]),
    unlock,
    supply: unlock.item.kind === 'Unit' ? unitSupplyLine(unlock.item.unit, industry, faction)
      : industry && unlock.item.kind === 'Building' && industryProduct(unlock.item.building) ? `${needText(buildingIndustryCosts(unlock.item.building))}. ${industryBuildingRecipe(unlock.item.building)}.`
      : null,
    strength: unlock.unit_ranged ? `${unlock.unit_ranged} ranged` : unlock.unit_strength ? `${unlock.unit_strength} strength` : unlock.city_strength ? `+${unlock.city_strength} city strength` : null,
    upgradeFrom: null,
    notes: [],
    upgrades: [],
    wonder: unlock.item.kind === 'Building' && isGreatWork(unlock.item.building),
    tech,
  }));
  const effect = (label: string, extra: Partial<TechCardUnlock> = {}): TechCardUnlock =>
    ({ label, key: null, icon: effectIcon(label), kind: 'Effect', yields: [], strength: null, upgradeFrom: null, notes: [], upgrades: [], unlock: null, wonder: false, tech, ...extra });
  const unitRow = (unit: UnitKind) => items.find((item) => item.unlock?.item.kind === 'Unit' && item.unlock.item.unit === unit);
  const effects: TechCardUnlock[] = [];
  const lines = techCardEffectsFor(faction, tech, industry);
  if (research.ocean_tech === tech) lines.unshift('With Sailing, cross Ocean to the east and found self-managing colonies');
  // A rule that only describes a unit this card unlocks belongs in that unit's row, so the card never states a unit's stats twice.
  for (const label of lines) {
    const detail = parseUpgradeDetail(label);
    const target = detail && unitRow(detail.unit);
    if (detail && target) {
      const note = unitNote(detail.clauses);
      if (note) target.notes.push(note);
      // The upgrade path reads "From Fighter" on the unit's own row, like "From Tank" (user, 2026-10-25: never a separate "can upgrade" row).
      target.upgradeFrom = itemName({ kind: 'Unit', unit: detail.fromUnit }, faction);
    }
  }
  for (const label of lines) {
    const upgrade = parseUpgradeEffect(label);
    const target = upgrade && unitRow(upgrade.to);
    if (target && upgrade) {
      target.upgradeFrom = itemName({ kind: 'Unit', unit: upgrade.from }, faction) + (/ and lose the bow$/.test(label) ? ' (loses the bow)' : '');
      continue;
    }
    const detail = parseUpgradeDetail(label);
    if (detail && unitRow(detail.unit)) continue;
    // "Stealth aircraft cost Silicon instead of Oil": the material is on each Stealth unit's row.
    const supply = /^(\w+) .+? cost (Iron|Niter|Coal|Oil|Silicon)\b/.exec(label);
    if (supply && items.some((item) => item.unlock?.item.kind === 'Unit' && unitCosts(item.unlock.item.unit, false).some((c) => c.kind === supply[2]) && item.label.startsWith(`${supply[1]} `))) continue;
    effects.push(effect(label, PERCENT_EFFECT.test(label) ? { today: todayText(research, tech) } : {}));
  }
  const reveals = revealedByTech(tech, industry).map((resource): TechCardUnlock => ({
    label: `Reveals ${resource} on the map${faction === 'Germany' && resource === 'Iron' ? ' · your deposits give twice as much' : ''}`, key: null, icon: `resource-${resource.toLowerCase()}`, kind: 'Effect',
    yields: [], strength: null, upgradeFrom: null, notes: [], upgrades: [], unlock: null, wonder: false, tech,
  }));
  return [...items, ...effects, ...reveals].map((entry, index) => ({ entry, index }))
    .sort((a, b) => rank(a.entry) - rank(b.entry) || a.index - b.index).map(({ entry }) => entry);
}

/** An upgrade line's clauses as a unit subline: "strikes 7 tiles, guards 5", "strikes and scouts anywhere on the map; only Stealth Fighters stop it". */
function unitNote(clauses: string[]): string {
  const reach: [string, string][] = [];
  const rest: string[] = [];
  for (const clause of clauses) {
    const strike = /^strike up to (\d+) tiles away$/.exec(clause);
    const guard = /^guard (\d+) tiles around (?:their|its) city$/.exec(clause);
    const stop = /^only (.+) intercept (?:them|it)$/.exec(clause);
    if (strike?.[1]) reach.push(['strikes', strike[1]]);
    else if (guard?.[1]) reach.push(['guards', guard[1]]);
    else if (clause === 'strike and scout anywhere on the map') rest.push('strikes and scouts anywhere on the map');
    else rest.push(stop?.[1] ? `only ${stop[1]} stop it` : clause);
  }
  const reachText = reach.map(([verb, n], i) => `${verb} ${n}${i === 0 ? ' tiles' : ''}`).join(', ');
  return [reachText, ...rest].filter(Boolean).join('; ');
}

/** The card leads with what is most worth wanting: a wonder, then a building, a unit, an improvement, an effect;
 * a unit-upgrade line ("Spearmen can upgrade to Phalangites") comes last. */
function rank(entry: TechCardUnlock) {
  if (entry.wonder) return 0;
  if (entry.kind === 'Building') return 1;
  if (entry.kind === 'Unit') return 2;
  // A resource reveal precedes bonuses to its deposits: first find Oil, then Oil Wells gain Gold.
  if (/^Reveals (Iron|Niter|Coal|Oil|Silicon) on the map/.test(entry.label)) return 3;
  if (entry.kind === 'Improvement' || entry.upgrades.length) return 3;
  return /can upgrade to/.test(entry.label) ? 5 : 4;
}

/** A card keeps the point of a long rule on one line; its detail card has the exact rule. */
export function benefitLine(entry: TechCardUnlock): string {
  const { label } = entry;
  if (entry.kind !== 'Effect') return label;
  return label
    .replace(/^Reveals (.+?) on the map(?: · .*)?$/, 'Reveals $1')
    .replace(/^Wheat Farms and Pastures upgrade: .*\(\+1 Food\)$/, 'Wheat Farm/Pasture +1 Food')
    .replace(/^Mines upgrade: .*\(\+1 Production\)$/, 'Mines +1 Production')
    .replace(/^Mines upgrade: Deep Mine \(\+1 Gold on Copper, \+1 Production on Iron and Coal\)$/, 'Mines +1 Production, Copper +1 Gold')
    .replace(/^Mines upgrade: Deep Mine \(\+1 Production on Iron and Coal\)$/, 'Iron and Coal Mines +1 Production')
    .replace(/^Mines upgrade: Deep Mine \(\+1 Gold on Copper\)$/, 'Copper Mines +1 Gold')
    .replace(/^Quarries upgrade: .*\(\+1 Production\)$/, 'Quarries +1 Production')
    .replace(/^Siege: full damage to Walls up to level (\w+)$/, 'Siege: Walls $1')
    .replace(/^Units can (?:buy|equip) Siege: full damage to Walls level I$/, 'Equip Siege: Walls I')
    .replace(/^Units that start a turn on a road get \+2 moves$/, 'Road start: +2 moves')
    // The full line stays in the hover; the card keeps each rule to two lines.
    .replace(/^(\+1 \w+) for each Workshop, .+$/, 'Workshops and upgrades $1')
    .replace(/^(\+1 \w+) for each Library, .+$/, 'Libraries and upgrades $1')
    .replace(/^Land units cost 10% less Production$/, 'Land units 10% cheaper')
    .replace(/^Factories, Stock Exchanges and Research Labs no longer need Coal or Oil$/, 'Factories, Stock Exchanges and Labs need no Coal or Oil')
    .replace(/^Reveal the whole map to your team; units still need sight$/, 'Reveal the whole map to your team')
    .replace(/^Reveals the map 5 tiles beyond your borders, then 1 more tile every 5 turns\. Shows the population and improvements of empires you have met, even in fog\.$/, 'Reveals the map 5 tiles past your borders, +1 every 5 turns. Shows met empires’ population and improvements in fog.')
    .replace(/^Each Research Lab gains (.+)$/, 'Research Labs $1')
    .replace(/^Upgrade Gold costs −50%$/, 'Upgrade Gold −50%')
    .replace(/^Each Biplane can upgrade to either one, your choice$/, 'Biplanes upgrade to either one');
}

/** A research card's shortest wording (the tech tree's cards); the hovers keep the full line. */
export const techCardLine = (entry: TechCardUnlock) => benefitLine(entry)
  .replace(/^Can build (.+?) \((.+)\)$/, '$1 $2')
  .replace(/^.+? upgrade: (.+?) \((.+)\)$/, '$1 $2');
