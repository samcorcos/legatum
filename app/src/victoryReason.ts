// scoring.rs prefixes the reason with free-form seat names. The report and
// chronicle already name the winner, so only carry over known victory details.
export function victorySuffix(reason: string): string {
  // A team that never fought a rival had as much VP or more, and could not win.
  const among = ' among teams that fought a rival';
  if (reason.endsWith(among)) return `${victorySuffix(reason.slice(0, -among.length))}${among}`;
  const hold = reason.match(/ held (\d+) of (\d+) VP for (\d+) turns$/);
  if (hold) return ` by holding ${hold[1]} of ${hold[2]} VP for ${hold[3]} turns`;
  const limit = reason.match(/ has the most VP \((\d+)\) at the turn limit$/);
  if (limit) return ` with the most VP (${limit[1]}) at the turn limit`;
  if (reason.endsWith(" holds the last capital: every rival's capital has fallen")) return ' by holding the last capital';
  if (reason.endsWith(' is the last team standing')) return ' as the last team standing';
  return '';
}
