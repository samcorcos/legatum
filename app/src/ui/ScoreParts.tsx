// A team's score as a line: the total first (when given), then each part that scored, "1 city: 100 · 19 population: 190".
// Each piece never breaks inside itself, so a narrow line wraps only between pieces. Parts with none are left out.
import type { CSSProperties } from 'react';
import { partText, thousands, type ScoreLine } from '../score';

const KEEP: CSSProperties = { whiteSpace: 'nowrap' };

export function ScoreParts({ lines, total }: { lines: ScoreLine[]; total?: number }) {
  const pieces = [...(total === undefined ? [] : [thousands(total)]), ...lines.filter((l) => l.count > 0).map(partText)];
  return <>{pieces.map((p, i) => <span key={i}>{i > 0 && ' · '}<span style={KEEP}>{p}</span></span>)}</>;
}
