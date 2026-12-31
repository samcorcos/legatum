// What a building gives an Indian city that loses yields to corruption, in the engine's own before-and-after numbers (core
// `economy::BuildingGain`), and what corruption takes from it. Nothing here works out a yield: it only words the numbers the
// view carries. Every other city shows the listed yields.
import { BUILDING_KINDS, BUILDING_STATS, RULES, buildingStatsFor, itemName, itemSummary } from './data';
import { withArticle } from './resources';
import { andList } from './rivalWin';
import type { BuildingGain, BuildingKind, CityCorruption, Yields } from './types';
import { YIELD_KEYS, YIELD_LABEL } from './ui/yieldKeys';

const nonzero = (y: Partial<Yields>) => YIELD_KEYS.filter((k) => y[k]);
/** "2 Food", "1 Production", ... for every yield that isn't 0. */
const amounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`);
const signedAmounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${y[k]! > 0 ? '+' : '−'}${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`).join(', ');
const each = (value: (k: keyof Yields) => number) => Object.fromEntries(YIELD_KEYS.map((k) => [k, value(k)])) as unknown as Yields;
const name = (building: BuildingKind) => itemName({ kind: 'Building', building }, 'India');

/**
 * `gain.total` in two parts that always add up to it: what the building makes, and what it wins back from corruption. A
 * yield on which corruption takes a share of the building's own output has no second part.
 */
export function gainParts(gain: BuildingGain): { makes: Yields; back: Yields } {
  const back = each((k) => Math.max(0, gain.won_back[k]));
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

/** Food counts before the city's empire pools it by road, so a city on such a road says so wherever its Food changes. */
const unshared = (gain: BuildingGain, corruption: CityCorruption) => gain.total.food !== 0 && corruption.shares_food;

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
export function rowHere(building: BuildingKind, gain: BuildingGain, corruption: CityCorruption, farms = 0): string | null {
  const made = product(building);
  if (!made) return null;
  const shared = unshared(gain, corruption) ? ' (before Food is shared)' : '';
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
  const made = signedAmounts(each((k) => gain.total[k] - gain.won_back[k]));
  return listed && made ? text.replaceAll(listed, `${made} before corruption`) : text;
}

/** The advisor's sentence about a building in a corrupt city. Null for a building that makes no yields. */
export function gainSentence(building: BuildingKind, city: string, gain: BuildingGain, corruption: CityCorruption): string | null {
  const made = product(building);
  if (!made) return null;
  const { makes, back } = gainParts(gain);
  const bits = [['adds', amounts(each((k) => Math.max(0, makes[k])))], ['wins back', amounts(back)]] as const;
  const clause = bits.filter(([, list]) => list.length).map(([verb, list]) => `${verb} ${andList(list)}`).join(' and ');
  if (clause) return `${name(building)} ${clause} in ${city}${unshared(gain, corruption) ? ', before Food is shared' : ''}.`;
  const use = otherUse(building);
  return `${name(building)} adds no extra ${made} in ${city}${use ? `, but ${use.sentence}` : ''}.`;
}

/** The city panel's line: why this city loses yields, and how much. Null when it loses nothing. */
export const corruptionText = (city: string, corruption: CityCorruption | null | undefined): string | null =>
  corruption ? `${city} is ${corruption.distance} tiles from the capital, so corruption takes ${andList(amounts(corruption.lost))} a turn.` : null;

/** What corruption is, for the line's tip: the limits on it only where they change this city's loss. */
export const corruptionRule = (corruption: CityCorruption, office: boolean): string => [
  `A city loses ${RULES.indiaYieldPercentPerHex}% of its yields for every tile beyond ${RULES.indiaCapitalRadius} from the capital${corruption.at_limit ? ', up to 100%' : ''}.`,
  office ? 'The Revenue Office here halves that rate.' : 'A Revenue Office halves that rate.',
  corruption.at_minimum ? 'Production never falls below 3.' : '',
].filter(Boolean).join(' ');
