// A battle record painted as tally marks, one per battle, enemy or city, like the marks on a bomber's nose.
// Past `cap` the row ends in "+N" so a long career stays one row.
import { tallyLabel, type TallyKind } from '../battleRecord';
import type { BattleRecord } from '../types';
import { Icon } from './bits';
import './tallyMarks.css';


export function TallyMarks({ kind, count, cap, size }: { kind: TallyKind; count: number; cap: number; size: number }) {
  const shown = Math.min(count, cap);
  return <span className={`tally tally-${kind}`} role="img" aria-label={tallyLabel[kind](count)} data-tally={kind} data-count={count}>
    {Array.from({ length: shown }, (_, i) => <Icon key={i} name={`ui-tally-${kind}`} size={size} />)}
    {count > cap && <span className="tally-more">+{count - cap}</span>}
  </span>;
}

/** The unit card's record: each kind the unit has, as marks. Null for a unit that has not fought. */
export function RecordTally({ record, cap = 6, size = 14 }: { record: BattleRecord | null | undefined; cap?: number; size?: number }) {
  const battles = record?.battles ?? 0, cities = record?.cities ?? 0;
  if (!battles && !cities) return null;
  const counts: [TallyKind, number][] = [['battle', battles], ['kill', record?.kills ?? 0], ['city', cities]];
  return <span className="record-tally">{counts.filter(([, n]) => n > 0).map(([k, n]) => <TallyMarks key={k} kind={k} count={n} cap={cap} size={size} />)}</span>;
}
