// A battle record painted as tally marks, one per battle, enemy or city, like the marks on a bomber's nose.
// Past `cap` the row ends in "+N" so a long career stays one row (no "+N" where the count is written beside it).
import { tallyLabel, type TallyKind } from '../battleRecord';
import type { CSSProperties } from 'react';
import type { BattleRecord } from '../types';
import { Icon } from './bits';
import './tallyMarks.css';


/** `start` numbers the first mark, so rows of a record can stamp in one after another. `label` overrides what a screen reader hears; `null` hides the marks when visible words beside them say it. */
export function TallyMarks({ kind, count, cap, size, label, start = 0 }: { kind: TallyKind; count: number; cap: number; size: number; label?: string | null; start?: number }) {
  const shown = Math.min(count, cap);
  const a11y = label === null ? { 'aria-hidden': true } : { role: 'img', 'aria-label': label ?? tallyLabel[kind](count) };
  return <span className={`tally tally-${kind}`} {...a11y} data-tally={kind} data-count={count}>
    {Array.from({ length: shown }, (_, i) => <span key={i} className="tally-mark" style={{ '--i': start + i } as CSSProperties}><Icon name={`ui-tally-${kind}`} size={size} /></span>)}
    {count > cap && label !== null && <span className="tally-more">+{count - cap}</span>}
  </span>;
}

/** The unit card's record: each kind the unit has, as marks with its count in words. Null for a unit that has not fought. */
export function RecordTally({ record, cap = 6, size = 16 }: { record: BattleRecord | null | undefined; cap?: number; size?: number }) {
  const battles = record?.battles ?? 0, cities = record?.cities ?? 0;
  if (!battles && !cities) return null;
  const counts: [TallyKind, number][] = [['battle', battles], ['kill', record?.kills ?? 0], ['city', cities]];
  return <span className="record-tally">{counts.filter(([, n]) => n > 0).map(([k, n]) =>
    <span key={k} className="record-tally-group"><TallyMarks kind={k} count={n} cap={cap} size={size} label={null} /><span className="record-tally-words">{tallyLabel[k](n)}</span></span>)}</span>;
}
