// scoring.rs prefixes the reason with free-form seat names. The report and
// chronicle already name the winner, so only carry over known victory details.
export function victorySuffix(reason: string): string {
  const hold = reason.match(/ held (\d+) of (\d+) VP for (\d+) turns$/);
  if (hold) return ` by holding ${hold[1]} of ${hold[2]} VP for ${hold[3]} turns`;
  const limit = reason.match(/ has the most VP \((\d+)\) at the turn limit$/);
  if (limit) return ` with the most VP (${limit[1]}) at the turn limit`;
  // Blitz: the target wins at once, and score breaks a tie on the last turn.
  const reached = reason.match(/ reached (\d+) of (\d+) VP$/);
  if (reached) return ` by reaching ${reached[1]} of ${reached[2]} VP`;
  const tie = reason.match(/ wins the tie on (\d+) VP with a score of (\d+)$/);
  if (tie) return ` on the tie-break: ${tie[1]} VP and a score of ${Number(tie[2]).toLocaleString('en-US')}`;
  const score = reason.match(/ has the highest score \((\d+)\) at the turn limit$/);
  if (score) return ` with the highest score (${Number(score[1]).toLocaleString('en-US')}) at the turn limit`;
  if (reason.endsWith(" holds the last capital: every rival's capital has fallen")) return ' by holding the last capital';
  if (reason.endsWith(' is the last team standing')) return ' as the last team standing';
  return '';
}
