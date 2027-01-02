import type { ReactNode } from 'react';
import { Amounts } from './Amounts';

const plain = (text: string) => text.toLowerCase().replace(/[.\s]+$/, '');
/** A build row's details: each line once, dropping one that a longer line already says. */
export function RowDetails({ lines, children }: { lines: (string | null | undefined)[]; children?: ReactNode }) {
  const said = lines.filter((line): line is string => !!line);
  const kept = said.filter((line, i) => !said.some((other, j) => j !== i && `. ${plain(other)}`.includes(`. ${plain(line)}`) && (plain(other) !== plain(line) || j < i)));
  return <>{kept.map((line) => <p key={line}><Amounts text={line} /></p>)}{children}</>;
}
