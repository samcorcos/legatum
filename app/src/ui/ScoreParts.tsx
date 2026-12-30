// A team's score as a line, each part that scored: "1 city: 100 · 19 population: 190". A part never breaks inside itself,
// and a line never starts or ends on a dot: each dot sits in the space before its part, and the first piece of every line
// has that space clipped away. Parts with none are left out.
import type { CSSProperties } from 'react';
import { partText, type ScoreLine } from '../score';

const DOT = '1em';
const CLIP: CSSProperties = { display: 'block', overflow: 'hidden' };
const LINE: CSSProperties = { display: 'flex', flexWrap: 'wrap', marginLeft: `-${DOT}` };
const PIECE: CSSProperties = { whiteSpace: 'nowrap' };
const GAP: CSSProperties = { display: 'inline-block', width: DOT, textAlign: 'center' };

/** Only the parts: the caller puts the name beside them or above them. */
export function ScoreParts({ lines }: { lines: ScoreLine[] }) {
  const parts = lines.filter((l) => l.count > 0).map(partText);
  return <span style={CLIP}><span style={LINE}>{parts.map((p, i) => <span key={i} style={PIECE}><span style={GAP}> · </span>{p}</span>)}</span></span>;
}
