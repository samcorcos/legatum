import type { AmountUnit } from './amountParts';
import type { TechCardUnlock } from './techCardUnlocks';
import { techCardLine } from './techCardUnlocks';
import { YIELD_LABEL } from './yieldKeys';

/** What stands under a benefit's picture on the tree: a number with a yield's icon, or with a mark of its own. */
export type TechChip = { n: string; unit: AmountUnit } | { n: string; icon: string } | { n: string };

const YIELD = '(Food|Production|Gold|Science)';
/** Rules that carry a number in words, and the mark that says what it counts. */
const RULES: [RegExp, (m: RegExpExecArray) => TechChip][] = [
  [/^(?:Equip )?Siege: Walls (\w+)/, (m) => ({ n: m[1]!, icon: 'ui-siege' })],
  [/^Reveal/, () => ({ n: '', icon: 'ui-eye' })],
  [/^Cities see (\d+) tiles? farther/, (m) => ({ n: `+${m[1]}`, icon: 'ui-eye' })],
  [/^Shared Food bonus rises to (\+\d+%)/, (m) => ({ n: m[1]!, unit: 'Food' })],
  [new RegExp(`([+−]\\d+%?) ${YIELD}\\b`), (m) => ({ n: m[1]!, unit: m[2] as AmountUnit })],
  [/^Food that builds makes (\d+%) more/, (m) => ({ n: `+${m[1]}` })],
  [/Gold purchases cost (\d+%) less/, (m) => ({ n: `−${m[1]}`, unit: 'Gold' })],
  [/^Upgrade Gold (−\d+%)/, (m) => ({ n: m[1]!, unit: 'Gold' })],
  [/^Technologies .+ cost (\d+%) less/, (m) => ({ n: `−${m[1]}`, unit: 'Science' })],
  [/^Land units (\d+%) cheaper/, (m) => ({ n: `−${m[1]}`, unit: 'Production' })],
  [/(\+\d+) moves/, (m) => ({ n: m[1]!, icon: 'mark-move' })],
  [/\bheal (\d+) more/, (m) => ({ n: `+${m[1]}`, icon: 'mark-heal' })],
  [/\bgives? (\d+) more a turn/, (m) => ({ n: `+${m[1]}`, icon: 'improvement-mine' })],
  [/^Adds (\d+) /, (m) => ({ n: `+${m[1]}`, icon: 'resource-iron' })],
  [/earn (\d+) more experience/, (m) => ({ n: `+${m[1]}`, icon: 'ui-trend-up' })],
  [/within (\d+) tiles/, (m) => ({ n: `${m[1]} tiles` })],
  [/^Hangars hold (\d+) aircraft/, (m) => ({ n: m[1]!, icon: 'unit-fighter' })],
];

/** The short figure for a benefit, or null when its picture says it all (crossing the Coast). The full words are in the details. */
export function techChip(entry: TechCardUnlock): TechChip | null {
  const [first] = entry.yields;
  if (first) return { n: `${first[1] > 0 ? '+' : '−'}${Math.abs(first[1])}`, unit: YIELD_LABEL[first[0]] as AmountUnit };
  const strength = /^(\+?\d+) (.+)$/.exec(entry.strength ?? '');
  if (strength) return { n: strength[1]!, icon: strength[2] === 'ranged' ? 'unit-archer' : strength[2] === 'city strength' ? 'fortify' : 'ui-tally-battle' };
  if (entry.kind !== 'Effect' && entry.kind !== 'Improvement') return null;
  const line = techCardLine(entry);
  for (const [rule, chip] of RULES) { const m = rule.exec(line); if (m) return chip(m); }
  return null;
}
