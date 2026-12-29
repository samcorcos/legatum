import { missionsOn } from '../missions/model';
import { eraName, eraNumeral, techTurns } from '../ui/eraResearch';
import { isIndustryMode } from '../industry';
import { BUILDING_STATS, FACTION_PIECES, RULES, buildingCardStats, buildingMinPopulation, nileWonder, GREAT_WORK_VP, GERMANY_FACTORY_NOTE, techName, greatWorkRequirement, isGreatWork, itemDescription, itemSummary, itemIcon, itemKey, itemName, sameItem, theName, uniquePieceGain } from '../data';
import { addsText, onlyAddsRules, pieceComparison, standardText } from '../pieceCompare';
import { TECH_QUOTE } from '../techQuotes';
import { techCardUnlocks, techUnlockSummary } from '../ui/techCardUnlocks';
import { vowelSound } from '../plural';
import type { BuildingKind, CityView, Faction, PlayerView, ProductionItem, TechId, UnitKind } from '../types';

/** One unlock on the card: an item you can now build, or a tech effect with no item behind it. */
export interface UnlockTile {
  /** `itemKey` of the item; null for an effect. These are the keys the "new" set tracks. */
  key: string | null;
  name: string;
  /** What the component's painted miniature is looked up from (`unlockArt.ts` `unlockEntryArt`): the item (null for an effect), the tech and faction. */
  item: ProductionItem | null;
  tech: TechId;
  faction: Faction;
  icon: string;
  kind: 'Unit' | 'Building' | 'Wonder' | 'Project' | 'Improvement' | 'Effect';
  cost: number | null;
  /** Build time in the best city that can build it now (the city named by `show`, when it is that one). */
  turns: number | null;
  inCity: string | null;
  /** One plain sentence on what it does, from the rules data. Null for an effect, whose name already says it. */
  sentence: string | null;
  /** Why this faction cannot build it yet (core `locked_note`): the sentence says this instead, and the tile shows no price. */
  locked: string | null;
  upgradeFrom: string | null;
  /** What the technology's rule lines say about this unit (reach, guard, intercept, the supply it uses): shown under the sentence. */
  notes: string[];
  /** The units a merged upgrade rule sends to (empty for every other tile). */
  upgrades: { from: UnitKind; to: UnitKind }[];
}

export interface UnlockCard {
  tech: TechId;
  kicker: string;
  quote: string;
  icon: string;
  tiles: UnlockTile[];
  /** Where "Show ... in ..." goes: the first unlocked item some city can build now. Null: the primary is Continue. */
  show: { item: ProductionItem; itemName: string; city: number; cityName: string } | null;
  /** The research that carries on, with what it unlocks. */
  next: { name: string; turns: number | null; unlocks: string | null } | null;
  /** No research is set and some is available: the card says so and offers "Choose research". */
  chooseNext: boolean;
  /** What Return does: show the unlock in a city; else open the tech panel when research is idle; else just close. */
  primary: 'show' | 'research' | 'continue';
  /** Item keys this card unlocks: the entries the "new" marks follow. */
  keys: string[];
}

/** Plural-form names read without an article ("Build Walls", never "a Walls"). */
const PLURAL_NAMES = new Set(['Walls']);
const withArticle = (name: string) => PLURAL_NAMES.has(name) ? name : `${vowelSound(name) ? 'an' : 'a'} ${name}`;
const firstSentence = (text: string) => (text.split(/\.\s/)[0] ?? '').replace(/\.$/, '');
/** A faction replacement's prose restates its name, price and tech; the sentence keeps only what it does. */
const stripReplacement = (text: string) => text.replace(/^[^:]+ replaces [^:]+:\s*/, '').replace(/^\d+ Production,\s*/, '').replace(/;\s*requires [^;.]+\.?$/, '');

/** Whether `line` already states `rule`: it holds the rule's opening words ("Upgrading a melee unit ..."), ignoring case. */
const statesRule = (line: string, rule: string) => line.toLowerCase().includes(rule.toLowerCase().split(/\s+/).slice(0, 4).join(' '));

/** What a building or unit does, in one plain sentence, in the faction's own words and numbers. */
export function unlockSentence(item: ProductionItem, faction: Faction, missions = false, industry = false): string {
  const sentence = plainSentence(item, faction, undefined, missions, industry);
  // A faction piece also says how it differs from the standard item it replaces.
  const c = pieceComparison(faction, item);
  if (!c) return sentence;
  // A unique piece's own line already states its rules. When every rule the comparison adds is one of those (Rome's Castrum),
  // the card says once that its numbers match instead of repeating the rule. A comparison rule the line lacks (India's
  // Revenue Office pays no upkeep) keeps the full comparison, so the card never drops a benefit.
  const unique = FACTION_PIECES[faction];
  if (onlyAddsRules(c) && unique && sameItem(item, unique.item) && c.rules.every((r) => statesRule(sentence, r.text))) {
    return plainSentence(item, faction, `same as ${theName(c.against)}`, missions, industry);
  }
  return c.mode === 'adds' ? `${sentence}. ${addsText(c).replace(/\.$/, '')}` : `${sentence}. ${standardText(c)}`;
}

const WONDER_YIELDS = [['food', 'Food'], ['production', 'Production'], ['gold', 'Gold'], ['science', 'Science']] as const;

/** A world wonder's card line, built from its stat line and requirement: "Build it on a chosen tile: +1 Food in its city, and its builder scores +1 VP while holding it. Needs a Library in the same city." */
export function wonderSentence(building: BuildingKind, faction: Faction, missions = false): string {
  const yields = buildingCardStats(faction, building).yields as Partial<Record<(typeof WONDER_YIELDS)[number][0], number>>;
  const gain = nileWonder(faction, building) ? '0 Production' : WONDER_YIELDS.filter(([k]) => (yields[k] ?? 0) > 0).map(([k, name]) => `+${yields[k]} ${name}`).join(', ');
  const base = missions ? `Build it for a mission, on a chosen tile: ${gain} in its city.` : `Build it on a chosen tile: ${gain ? `${gain} in its city, and ` : ''}its builder scores +${GREAT_WORK_VP} VP while holding it.`;
  const req = greatWorkRequirement(building);
  if (!req) return base;
  const [needs, count] = req;
  const name = itemName({ kind: 'Building', building: needs }, faction);
  return `${base} Needs ${withArticle(name)} in the same city${count > 1 ? ` and ${count === 2 ? 'a second' : `${count - 1} more`} in another city` : ''}.`;
}

/** A faction goal building is built where its rule says, not "in any city", and its blurb opens with who may build it, so the card states its own line: where or when to build it and its VP (growth and mending live in the Guide). */
const GOAL_BUILDING_LINE: Partial<Record<BuildingKind, (missions: boolean) => string>> = {
  ImperialDiwan: (missions) => `Build the Imperial Diwan once every city you own has a Revenue Office: ${missions ? 'it can count toward a mission' : `whoever holds its city scores ${RULES.factionGoals.India.vp} VP`}`,
  WallsOfConstantinople: (missions) => `Build the Walls of Constantinople in your first capital: stronger Walls, ${missions ? 'and they can count toward a mission' : `worth ${RULES.factionGoals.Byzantium.vp} VP while they stand`}`,
};

function plainSentence(item: ProductionItem, faction: Faction, sameAs?: string, missions = false, industry = false): string {
  const name = itemName(item, faction);
  const description = itemDescription(item, faction, industry, missions);
  if (item.kind === 'Project' || item.kind === 'Improvement') return description;
  if (item.kind === 'Building' && GOAL_BUILDING_LINE[item.building]) return GOAL_BUILDING_LINE[item.building]!(missions);
  // A faction's unique piece is structured data (numbers and rule sentences), never prose to strip.
  const minPopulation = item.kind === 'Building' ? buildingMinPopulation(item.building, industry) : 0;
  if (industry && item.kind === 'Building') {
    const summary = itemSummary(item, faction, true).replace(/\.$/, '');
    switch (item.building) {
      case 'FertilizerWorks':
        return `Build a Fertilizer Works in a city with a Mill and a working Farm. ${summary}`;
      case 'HaberBoschPlant':
        return `Build a Haber–Bosch Plant. ${summary}`;
      case 'MunitionsWorks':
        return `Build a Munitions Works in a city of ${minPopulation} or more. ${summary}`;
      case 'Factory': {
        const from = itemName({ kind: 'Building', building: 'Forge' }, faction);
        if (faction === 'Germany') return `Add a Factory to a Ruhr Foundry city of ${minPopulation} or more. ${summary}`;
        return `Upgrade ${withArticle(from)} to a Factory in a city of ${minPopulation} or more. ${summary}`;
      }
      case 'Forge':
        return `Upgrade a Workshop to ${withArticle(name)} in a city of ${minPopulation} or more. ${summary}`;
    }
  }
  const unique = FACTION_PIECES[faction];
  if (unique && sameItem(item, unique.item)) {
    const gain = uniquePieceGain(faction, sameAs);
    if (item.kind === 'Unit') return `Train ${withArticle(name)} in any city: ${gain}`;
    const stats = BUILDING_STATS[item.building];
    if (stats.predecessor) {
      const from = itemName({ kind: 'Building', building: stats.predecessor }, faction);
      return `Upgrade ${withArticle(from)} to ${withArticle(name)}${minPopulation ? ` in a city of ${minPopulation} or more` : ''}: ${gain}`;
    }
    return `Build ${withArticle(name)} in any city: ${gain}`;
  }
  if (item.kind === 'Unit') return `Train ${withArticle(name)} in any city: ${stripReplacement(firstSentence(description))}`;
  if (isGreatWork(item.building)) return wonderSentence(item.building, faction, missions);
  const stats = BUILDING_STATS[item.building];
  // An upgrade's description is built from its fields ("+3 Production. Upgrades your Workshop. Needs 4 population."), so its first sentence is the gain.
  const upgrade = stats.predecessor;
  const plain = stripReplacement(description);
  let gain = firstSentence(plain);
  // A faction with no use for a yield keeps the rest of what the building does.
  if (!gain) gain = firstSentence(plain.replace(/^\.\s*/, '')).replace(/^No Science:/, 'no Science:');
  if (upgrade && faction === 'Germany' && item.building === 'Factory') {
    return `Add a Factory to a Ruhr Foundry city of ${minPopulation} or more: ${gain}. ${GERMANY_FACTORY_NOTE.replace(/\.$/, '')}`;
  }
  if (upgrade) {
    const from = itemName({ kind: 'Building', building: stats.predecessor! }, faction);
    return `Upgrade ${withArticle(from)} to ${withArticle(name)}${minPopulation ? ` in a city of ${minPopulation} or more` : ''}: ${gain}`;
  }
  return `Build ${withArticle(name)} in any city: ${gain}`;
}

/** The own city that builds `item` soonest right now, or null when none can. */
function bestCity(view: PlayerView, item: ProductionItem): { city: CityView; turns: number | null; cost: number } | null {
  const found = view.cities.filter((c) => c.owner === view.me && c.detail).flatMap((city) => {
    const option = city.detail!.options.find((o) => sameItem(o.item, item));
    return option && !option.resource_blocker ? [{ city, turns: option.turns > 0 ? option.turns : null, cost: option.cost }] : [];
  });
  return found.sort((a, b) => (a.turns ?? 1e9) - (b.turns ?? 1e9) || Number(b.city.is_capital) - Number(a.city.is_capital) || a.city.id - b.city.id)[0] ?? null;
}

/** The unlock card for a technology the viewer just finished, from the view after the turn. */
export function unlockCardFor(view: PlayerView, tech: TechId): UnlockCard {
  const faction = view.players.find((p) => p.id === view.me)?.faction ?? 'India';
  const era = view.research.catalog.find((t) => t.tech === tech)?.era ?? view.research.era;
  const unlocks = techCardUnlocks(view.research, tech, faction, isIndustryMode(view));
  const items = view.research.unlocks.filter((u) => u.tech === tech);
  const tiles = unlocks.map((entry): UnlockTile => {
    const unlock = entry.unlock;
    if (!unlock) return { key: null, name: entry.label, item: null, tech, faction, icon: entry.icon, kind: 'Effect', cost: null, turns: null, inCity: null, sentence: null, locked: null, upgradeFrom: null, notes: [], upgrades: entry.upgrades };
    const best = bestCity(view, unlock.item);
    const locked = unlock.locked_note ?? null;
    return { key: itemKey(unlock.item), name: unlock.name, item: unlock.item, tech, faction, icon: itemIcon(unlock.item, faction), kind: unlock.item.kind, cost: locked ? null : best?.cost ?? unlock.cost,
      turns: best?.turns ?? null, inCity: best?.city.name ?? null, sentence: locked ?? unlockSentence(unlock.item, faction, missionsOn(view), isIndustryMode(view)), locked, upgradeFrom: entry.upgradeFrom, notes: entry.notes, upgrades: [] };
  });
  const target = items.map((u) => ({ u, best: bestCity(view, u.item) })).find((x) => x.best);
  const current = view.research.current;
  const show = target?.best ? { item: target.u.item, itemName: target.u.name, city: target.best.city.id, cityName: target.best.city.name } : null;
  const chooseNext = !current && view.research.available.length > 0;
  const nextUnlocks = current ? techCardUnlocks(view.research, current, faction, isIndustryMode(view)).map(techUnlockSummary) : [];
  return {
    tech, quote: TECH_QUOTE[tech], icon: 'yield-science',
    kicker: `Technology discovered · Era ${eraNumeral(era)} · ${eraName(era)}`,
    tiles, keys: tiles.flatMap((t) => t.key ? [t.key] : []),
    show, primary: show ? 'show' : chooseNext ? 'research' : 'continue',
    chooseNext,
    next: current ? { name: techName(current, isIndustryMode(view)), turns: techTurns(view, current), unlocks: nextUnlocks.length ? nextUnlocks.join(', ') : null } : null,
  };
}
