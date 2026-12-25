// A team's score as a line: the lead (its rank, or its name with any total shown nowhere else), then each part that scored,
// "1st · 1 city: 100 · 19 population: 190". A part never breaks inside itself (the lead alone may wrap), and a line
// never starts or ends on a dot: each dot sits in the space before its part, and the first piece of every line has that
// space clipped away (the lead's is empty padding). Parts with none are left out.
import type { CSSProperties, ReactNode } from 'react';
import { partText, type ScoreLine } from '../score';

const DOT = '1em';
const CLIP: CSSProperties = { display: 'block', overflow: 'hidden' };
const LINE: CSSProperties = { display: 'flex', flexWrap: 'wrap', marginLeft: `-${DOT}` };
const PIECE: CSSProperties = { whiteSpace: 'nowrap' };
/** The lead alone may wrap: a team's name can be wider than a phone. */
const LEAD: CSSProperties = { minWidth: 0, paddingLeft: DOT };
const GAP: CSSProperties = { display: 'inline-block', width: DOT, textAlign: 'center' };

/** Without a lead, only the parts: the caller puts the name beside them or above them. */
export function ScoreParts({ lead, lines }: { lead?: ReactNode; lines: ScoreLine[] }) {
  const parts = lines.filter((l) => l.count > 0).map(partText);
  return <span style={CLIP}><span style={LINE}>{lead !== undefined && <span style={LEAD}>{lead}</span>}{parts.map((p, i) => <span key={i} style={PIECE}><span style={GAP}> · </span>{p}</span>)}</span></span>;
}
