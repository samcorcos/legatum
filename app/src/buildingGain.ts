// What a building gives one city, in the engine's own before-and-after numbers (core `economy::BuildingGain`), and what
// corruption takes from it. Nothing here works out a yield: it only words the numbers the view carries.
import { RULES } from './data';
import { andList } from './rivalWin';
import type { BuildingGain, CityCorruption, Yields } from './types';
import { YIELD_KEYS, YIELD_LABEL } from './ui/yieldKeys';

const nonzero = (y: Partial<Yields>) => YIELD_KEYS.filter((k) => y[k]);
/** "2 Food", "1 Production", ... for every yield that isn't 0. */
const amounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`);
const signedAmounts = (y: Partial<Yields>) => nonzero(y).map((k) => `${y[k]! > 0 ? '+' : '−'}${Math.abs(y[k]!)} ${YIELD_LABEL[k]}`).join(', ');

/**
 * `gain.total` in two parts that always add up to it: what the building makes, and what it wins back from corruption. A
 * yield on which corruption takes a share of the building's own output has no second part.
 */
export function gainParts(gain: BuildingGain): { makes: Yields; back: Yields } {
  const back = Object.fromEntries(YIELD_KEYS.map((k) => [k, Math.max(0, gain.won_back?.[k] ?? 0)])) as unknown as Yields;
  const makes = Object.fromEntries(YIELD_KEYS.map((k) => [k, gain.total[k] - back[k]])) as unknown as Yields;
  return { makes, back };
}

/** "+3 Gold, and wins back 2 Food, 1 Production, 4 Gold"; "Adds nothing" when no yield changes. */
export function gainText(gain: BuildingGain): string {
  const { makes, back } = gainParts(gain);
  const made = signedAmounts(makes), won = amounts(back).join(', ');
  return made && won ? `${made}, and wins back ${won}` : won ? `Wins back ${won}` : made || 'Adds nothing';
}

/** India's Revenue Office on its build row. `corrupt`: this city loses yields to corruption now. */
export function officeText(gain: BuildingGain, corrupt: boolean): string {
  const text = gainText(gain);
  if (!corrupt) return `${text}. No corruption here to halve`;
  return nonzero(gainParts(gain).back).length ? text : `${text}. Too little corruption here to win any back`;
}

/**
 * A yield building's build-row line with what this city really gets in place of the listed yields: "+1 Production here;
 * upgrades your Workshop". Null when the listed numbers are already right, or the line doesn't open with them.
 */
export function lineHere(line: string, listed: Partial<Yields>, gain: BuildingGain, extra: Partial<Yields> = {}): string | null {
  const shown = signedAmounts(listed);
  if (!shown || !line.startsWith(shown) || YIELD_KEYS.every((k) => gain.total[k] === (listed[k] ?? 0) + (extra[k] ?? 0))) return null;
  return `${gainText(gain)} here${line.slice(shown.length)}`;
}

/** The building's gain in a sentence: "adds 3 Gold and wins back 2 Food and 4 Gold". Null when it adds nothing. */
export function gainClause(gain: BuildingGain): string | null {
  const { makes, back } = gainParts(gain);
  const gains = Object.fromEntries(YIELD_KEYS.map((k) => [k, Math.max(0, makes[k])]));
  const bits = [['adds', amounts(gains)], ['wins back', amounts(back)]] as const;
  return bits.filter(([, list]) => list.length).map(([verb, list]) => `${verb} ${andList(list)}`).join(' and ') || null;
}

/** The city panel's line: why this city loses yields, and how much. Null when it loses nothing. */
export function corruptionText(city: string, corruption: CityCorruption | null | undefined): string | null {
  const lost = corruption ? amounts(corruption.lost) : [];
  return corruption && lost.length ? `${city} is ${corruption.distance} tiles from the capital, so corruption takes ${andList(lost)} a turn.` : null;
}

/** What corruption is, for the line's tip. */
export const corruptionRule = (office: boolean): string =>
  `A city loses ${RULES.indiaYieldPercentPerHex}% of its yields for every tile beyond ${RULES.indiaCapitalRadius} from the capital. ${office ? 'The Revenue Office here already halves that.' : 'A Revenue Office halves that.'}`;
