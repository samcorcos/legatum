// What a building gives its city, in the engine's own before-and-after numbers (core `economy::BuildingGain`), and what
// corruption takes from an Indian one. Nothing here works out a yield: it only words the numbers the view carries.
import { BUILDING_KINDS, BUILDING_STATS, RULES, buildingStatsFor, buildingUse, isWorkshopLine, itemName, itemSummary } from './data';
import { withArticle } from './resources';
import { andList } from './rivalWin';
import type { BuildingGain, BuildingKind, CityCorruption, Faction, Yields } from './types';
import { YIELD_KEYS, YIELD_LABEL } from './ui/yieldKeys';

const nonzero = (y: Partial<Yields>) => YIELD_KEYS.filter((k) => y[k]);
/** "2 Food", "1 Production", ... for every yield that isn't 0. */
const amounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`);
const signedAmounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${y[k]! > 0 ? '+' : '−'}${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`).join(', ');
const each = (value: (k: keyof Yields) => number) => Object.fromEntries(YIELD_KEYS.map((k) => [k, value(k)])) as unknown as Yields;
const nameOf = (building: BuildingKind, faction: Faction) => itemName({ kind: 'Building', building }, faction);

/**
 * `gain.total` in two parts that always add up to it: what the building makes, and what it wins back from corruption. A
 * yield on which corruption takes a share of the building's own output has no second part.
 */
export function gainParts(gain: BuildingGain): { makes: Yields; back: Yields } {
  const back = each((k) => Math.max(0, gain.won_back?.[k] ?? 0));
  return { makes: each((k) => gain.total[k] - back[k]), back };
}

/** What the building makes, as its listed yields name it: a Workshop's is "Production". Null for one that makes none. */
function product(building: BuildingKind, faction: Faction): string | null {
  if (building === 'FertilizerWorks') return YIELD_LABEL.food;
  const made = nonzero(buildingStatsFor(faction, building).yields);
  return made.length ? made.map((k) => YIELD_LABEL[k]).join(' or ') : null;
}

/** The rest of a building's summary, after its yields. An upgrade names the building this people has. */
const summaryRest = (building: BuildingKind, faction: Faction) => {
  const from = BUILDING_STATS[building].predecessor;
  return from ? `upgrades your ${nameOf(from, faction)}` : itemSummary({ kind: 'Building', building }, faction).split('; ').slice(1).join('; ');
};

/** What a building is for besides its yields: the next one on its line, or the rest of its summary. Null when there is nothing else. */
function otherUse(building: BuildingKind, faction: Faction): { row: string; sentence: string } | null {
  const next = BUILDING_KINDS.find((b) => BUILDING_STATS[b].predecessor === building);
  if (next) return { row: `needed for ${withArticle(nameOf(next, faction))}`, sentence: `you need it for ${withArticle(nameOf(next, faction))}` };
  const rest = summaryRest(building, faction);
  return rest ? { row: rest, sentence: `it ${rest}` } : null;
}

/** What an industrial building makes, for a build row: its recipe without what the goods are for. Like a yield, it is for each turn. */
export const shortRecipe = (recipe: string) => recipe.split(/\. | · /)[0]!.replace(/ each turn$/, '');

export interface BuildingTextContext {
  /** The city loses yields to corruption. */
  corrupt?: boolean;
  /** The game has Industry on. */
  industry?: boolean;
  /** Industry's recipe line, for a building that has one. */
  recipe?: string | null;
  /** The working Farms a Fertilizer Works would feed, and the Food its rule lists for them. */
  farms?: number;
  farmFood?: number;
}
/** The one wording of what a building gives its city, for every place that says it. */
export interface BuildingText {
  /** The build list's line. */
  row: string;
  /** The details: short lines that give each amount once. */
  tip: string[];
  /** The advisor's sentence. */
  sentence: (city: string) => string;
}

/**
 * What a building really gives its city. Null where the engine gives no number, and for a building other than Walls that makes
 * no yields: the listed text stands.
 */
export function buildingText(building: BuildingKind, faction: Faction, gain: BuildingGain | null | undefined, ctx: BuildingTextContext = {}): BuildingText | null {
  if (gain?.new_walls) {
    const total = `+${gain.new_walls.strength} city strength and ${gain.new_walls.health} Walls health.`;
    const gives = `Finished defenses give ${total}`;
    return { row: `${total} Fires when complete`, tip: [gives, ...buildingUse(building, faction)], sentence: (city) => `With ${nameOf(building, faction)} complete, ${city} has ${total} The city can then fire.` };
  }
  const made = product(building, faction);
  if (!gain || !made) return null;
  const some = nonzero(gain.total).length > 0;
  // Industry's own words for these say that Egypt gets no Production, and what they are for.
  if (!some && faction === 'Egypt' && isWorkshopLine(building)) return null;
  const { makes, back } = gainParts(gain);
  const plus = each((k) => Math.max(0, makes[k])), minus = each((k) => Math.min(0, makes[k]));
  const won = amounts(back), farms = ctx.farms ?? 0;
  const from = building === 'FertilizerWorks' && farms && !ctx.corrupt ? ` from ${farms} Farm${farms === 1 ? '' : 's'}` : '';
  const ups = signedAmounts(plus);
  const gains = ups && won.length ? `${ups}, and wins back ${won.join(', ')}` : won.length ? `Wins back ${won.join(', ')}` : ups && `${ups}${from}`;
  const shared = gain.shares_food && gain.total.food ? ' (before Food is shared)' : '';
  const costs = signedAmounts(minus);
  // Egypt's surplus Food is its build progress, and a hungry city eats first.
  const builds = faction === 'Egypt' && gain.total.food > 0 ? 'Surplus Food builds' : '';

  const headline = gains || `No extra ${made} here`;
  const here = gains && ctx.corrupt && building !== 'Market' ? ' here' : '';
  const office = faction !== 'India' || building !== 'Market' ? ''
    : !ctx.corrupt ? 'No corruption here to halve' : won.length ? '' : 'Too little corruption here to win any back';
  // Industry words the Fertilizer Works' own yield as if it were a recipe; the gain already says it.
  const recipe = building === 'FertilizerWorks' ? null : ctx.recipe;
  const rest = recipe || building === 'FertilizerWorks' ? '' : (gains ? summaryRest(building, faction) : otherUse(building, faction)?.row) ?? '';
  const perFarm = building !== 'FertilizerWorks' ? ''
    : ctx.corrupt ? `${farms ? `${farms} working Farm${farms === 1 ? '' : 's'}, +2 Food each` : '+2 Food for each working Farm'} before corruption`
      : !gains || gain.total.food === ctx.farmFood ? '+2 per working Farm' : '';
  const row = [[`${headline}${here}${costs ? '' : shared}`, rest].filter(Boolean).join('; '), perFarm || (recipe && shortRecipe(recipe)), costs && `${costs}${shared}`]
    .filter(Boolean).join(' · ') + [builds, office].filter(Boolean).map((s) => `. ${s}`).join('');

  const silk = gain.silk_road ? `Includes ${gain.silk_road} Gold from the Silk Road` : '';
  const sharing = gain.road_food ? `Your cities would gain about ${gain.road_food} Food a turn from sharing.` : '';
  const tip = [
    [`${[headline, costs].filter(Boolean).join(', ')}${shared}`, builds, office, silk].filter(Boolean).map((s) => `${s}.`).join(' '),
    ...buildingUse(building, faction, { industry: ctx.industry, sharing: !!sharing }), sharing, ...(recipe ? recipe.split(' · ').map((s) => (s.endsWith('.') ? s : `${s}.`)) : []),
  ].filter((line): line is string => !!line);

  const sentence = (city: string) => {
    const clause = ([['adds', amounts(plus)], ['wins back', won], ['costs', amounts(minus)]] as const)
      .filter(([, list]) => list.length).map(([verb, list]) => `${verb} ${andList(list)}`);
    const name = nameOf(building, faction), use = otherUse(building, faction);
    if (!gains) return `${name} adds no extra ${made} in ${city}${use ? `, but ${use.sentence}` : ''}.`;
    return `${name} ${andList(clause)} in ${city}${shared ? ', before Food is shared' : ''}.${builds ? ` ${builds}.` : ''}`;
  };
  return { row, tip, sentence };
}

/** The city panel's line: why this city loses yields, and how much. Null when it loses nothing. */
export const corruptionText = (city: string, corruption: CityCorruption | null | undefined): string | null =>
  corruption ? `${city} is ${corruption.distance} tiles from the capital, so corruption takes ${andList(amounts(corruption.lost))} a turn.` : null;

/** What corruption is, for the line's tip: the limits on it only where they change this city's loss. */
export function corruptionRule(corruption: CityCorruption, office: boolean): string[] {
  const rule = `Corruption takes ${RULES.indiaYieldPercentPerHex}% per tile beyond ${RULES.indiaCapitalRadius} from the capital${corruption.at_limit ? ', up to 100%' : ''}${corruption.at_minimum ? ', leaving at least 3 Production' : ''}. ${office ? 'The Revenue Office here' : 'A Revenue Office'} halves that rate.`;
  const lines = [rule];
  for (const k of YIELD_KEYS) {
    const less = (corruption.reduced ?? []).filter((s) => s.yields[k] > 0).map(({ label, yields, conversion }) => {
      const name = label.split(' (')[0]!;
      const source = conversion ? 'converting Science'
        : name === 'Governor' ? 'the governor'
        : name.endsWith(' project') ? `the ${name}` : name;
      return `${yields[k]} less from ${source}`;
    });
    if (less.length) lines.push(`The ${corruption.lost[k]} ${YIELD_LABEL[k]} includes ${andList(less)}.`);
  }
  return lines;
}
