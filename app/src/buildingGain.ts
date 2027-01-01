// What a building gives its city, in the engine's own before-and-after numbers (core `economy::BuildingGain`), and what
// corruption takes from an Indian one. Nothing here works out a yield: it only words the numbers the view carries.
import { BUILDING_KINDS, BUILDING_STATS, MONGOLS_SILK_ROAD, RULES, buildingStatsFor, isProductionBuilding, itemName, itemSummary } from './data';
import { withArticle } from './resources';
import { andList } from './rivalWin';
import type { BuildingGain, BuildingKind, CityCorruption, Faction, Yields } from './types';
import { YIELD_KEYS, YIELD_LABEL } from './ui/yieldKeys';

const nonzero = (y: Partial<Yields>) => YIELD_KEYS.filter((k) => y[k]);
/** "2 Food", "1 Production", ... for every yield that isn't 0. */
const amounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`);
const signedAmounts = (y: Partial<Yields>) => nonzero(y).sort((a, b) => Number(y[b]! > 0) - Number(y[a]! > 0))
  .map((k) => `${y[k]! > 0 ? '+' : '−'}${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`).join(', ');
const each = (value: (k: keyof Yields) => number) => Object.fromEntries(YIELD_KEYS.map((k) => [k, value(k)])) as unknown as Yields;
const name = (building: BuildingKind) => itemName({ kind: 'Building', building }, 'India');

/**
 * `gain.total` in two parts that always add up to it: what the building makes, and what it wins back from corruption. A
 * yield on which corruption takes a share of the building's own output has no second part.
 */
export function gainParts(gain: BuildingGain): { makes: Yields; back: Yields } {
  const back = each((k) => Math.max(0, gain.won_back?.[k] ?? 0));
  return { makes: each((k) => gain.total[k] - back[k]), back };
}

/** What the building makes, as its listed yields name it: a Workshop's is "Production". Null for one that makes none. */
function product(building: BuildingKind): string | null {
  if (building === 'FertilizerWorks') return YIELD_LABEL.food;
  const made = nonzero(buildingStatsFor('India', building).yields);
  return made.length ? made.map((k) => YIELD_LABEL[k]).join(' or ') : null;
}

/** What a building is for besides its yields: the next one on its line, or the rest of its summary. Null when there is nothing else. */
function otherUse(building: BuildingKind): { row: string; sentence: string } | null {
  const next = BUILDING_KINDS.find((b) => BUILDING_STATS[b].predecessor === building);
  if (next) return { row: `needed for ${withArticle(name(next))}`, sentence: `you need it for ${withArticle(name(next))}` };
  const rest = itemSummary({ kind: 'Building', building }, 'India').split('; ').slice(1).join('; ');
  return rest ? { row: rest, sentence: `it ${rest}` } : null;
}

/** Food counts before the empire's cities share it by road, so a city on such a road says so. */
const SHARED = ' (before Food is shared)';

/**
 * What the building really gives a city that loses nothing to corruption, where that isn't what `listed` says: `yields` for
 * the row's text, `note` for what the number leaves out. Null when the listed yields are right, or there is no number.
 */
export function realYields(building: BuildingKind, faction: Faction, gain: BuildingGain | undefined, listed: Partial<Yields> = buildingStatsFor(faction, building).yields): { yields: string; note: string } | null {
  if (!gain || !nonzero(gain.total).length) return null;
  const germanFood = faction === 'Germany' && isProductionBuilding(building) ? 1 : 0;
  const same = YIELD_KEYS.every((k) => gain.total[k] === (listed[k] ?? 0) - (k === 'food' ? germanFood : 0));
  // Egypt's Food builds while the city builds, and feeds it otherwise.
  const note = gain.total.food > 0 && faction === 'Egypt' ? ' (or build progress)' : gain.shares_food ? SHARED : '';
  if (same && !note) return null;
  return { yields: signedAmounts(gain.total), note };
}

/** `text` with the building's listed yields replaced by `real`, which goes in front when the text names none. */
export function withRealYields(text: string, building: BuildingKind, faction: Faction, real: string): string {
  const listed = signedAmounts(buildingStatsFor(faction, building).yields);
  return listed && text.includes(listed) ? text.replace(listed, real) : [real, text].filter(Boolean).join('; ');
}

/** A building's description, saying that its Gold counts the Silk Road that new Roadworks open. */
const silkRoad = (text: string, gain: BuildingGain) => !gain.after ? text
  : text.replace(MONGOLS_SILK_ROAD, `This includes the Silk Road: ${MONGOLS_SILK_ROAD[0].toLowerCase()}${MONGOLS_SILK_ROAD.slice(1)}`);

/** A building's description, with what the roads it lays bring here: the Silk Road, and an amount of shared Food in place of the percentage. */
export const roadText = (text: string, gain: BuildingGain): string => !gain.road_food ? silkRoad(text, gain)
  : `${silkRoad(text, gain).replace('shared Food, starting at +10%', 'shared Food')} At today’s harvest, sharing would add about ${gain.road_food} Food a turn across your cities.`;

/** "+3 Gold, and wins back 2 Food, 1 Production, 4 Gold". Empty when no yield changes. */
function gainText(gain: BuildingGain): string {
  const { makes, back } = gainParts(gain);
  const made = signedAmounts(makes), won = amounts(back).join(', ');
  return made && won ? `${made}, and wins back ${won}` : won ? `Wins back ${won}` : made;
}

/**
 * A building's build-row line in a city that loses yields to corruption: what it gives here in place of the listed yields,
 * and what else it is for. Null for a building that makes no yields. `farms`: the working Farms a Fertilizer Works would feed.
 */
export function rowHere(building: BuildingKind, gain: BuildingGain, farms = 0): string | null {
  const made = product(building);
  if (!made) return null;
  const shared = gain.shares_food ? SHARED : '';
  if (building === 'Market') {
    const little = nonzero(gainParts(gain).back).length ? '' : '. Too little corruption here to win any back';
    return `${gainText(gain) || `No extra ${made} here`}${shared}${little}`;
  }
  const text = gainText(gain);
  const here = text ? `${text} here${shared}` : `No extra ${made} here`;
  if (building === 'FertilizerWorks') return `${here} · ${farms ? `${farms} working Farm${farms === 1 ? '' : 's'}, +2 Food each` : '+2 Food for each working Farm'} before corruption`;
  const rest = text ? itemSummary({ kind: 'Building', building }, 'India').split('; ').slice(1).join('; ') : otherUse(building)?.row;
  return rest ? `${here}; ${rest}` : here;
}

/** The Office in a city that loses nothing to corruption: `listed` is its ordinary line. */
export const officeNearCapital = (listed: string): string => `${listed}. No corruption here to halve`;

/** The building's description with its listed yields marked as what it makes before corruption takes a share. */
export function beforeCorruption(text: string, building: BuildingKind, gain: BuildingGain): string {
  const listed = signedAmounts(buildingStatsFor('India', building).yields);
  const made = signedAmounts(each((k) => gain.total[k] - (gain.won_back?.[k] ?? 0)));
  return listed && made ? text.replaceAll(listed, `${made} before corruption`) : text;
}

/** The advisor's sentence about a building in a corrupt city. Null for a building that makes no yields. */
export function gainSentence(building: BuildingKind, city: string, gain: BuildingGain): string | null {
  const made = product(building);
  if (!made) return null;
  const { makes, back } = gainParts(gain);
  const bits = [['adds', amounts(each((k) => Math.max(0, makes[k])))], ['wins back', amounts(back)]] as const;
  const clause = bits.filter(([, list]) => list.length).map(([verb, list]) => `${verb} ${andList(list)}`).join(' and ');
  if (clause) return `${name(building)} ${clause} in ${city}${gain.shares_food ? ', before Food is shared' : ''}.`;
  const use = otherUse(building);
  return `${name(building)} adds no extra ${made} in ${city}${use ? `, but ${use.sentence}` : ''}.`;
}

/** The city panel's line: why this city loses yields, and how much. Null when it loses nothing. */
export const corruptionText = (city: string, corruption: CityCorruption | null | undefined): string | null =>
  corruption ? `${city} is ${corruption.distance} tiles from the capital, so corruption takes ${andList(amounts(corruption.lost))} a turn.` : null;

/** What corruption is, for the line's tip: the limits on it only where they change this city's loss. */
export const corruptionRule = (corruption: CityCorruption, office: boolean): string =>
  `Corruption takes ${RULES.indiaYieldPercentPerHex}% per tile beyond ${RULES.indiaCapitalRadius} from the capital${corruption.at_limit ? ', up to 100%' : ''}${corruption.at_minimum ? ', leaving at least 3 Production' : ''}. ${office ? 'The Revenue Office here' : 'A Revenue Office'} halves that rate.`;
