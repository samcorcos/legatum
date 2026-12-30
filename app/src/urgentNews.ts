// Urgent news from the last turn (#4132). The turn report stays closed after a turn, so This Turn names the news that
// needs the player and has no card or alarm of its own. `format.ts` marks those lines as it writes them.
import { feel } from './feel';
import { URGENT_ORDER, type ReportLine } from './format';
import { useGame, type TurnReport } from './store';
import type { PlayerView } from './types';

/** This seat's urgent lines, most urgent first. */
export const urgentNews = (report: TurnReport | null, seat: number): ReportLine[] =>
  (report?.lines[seat] ?? []).filter((l) => l.urgent)
    .sort((a, b) => URGENT_ORDER.indexOf(a.urgent!.kind) - URGENT_ORDER.indexOf(b.urgent!.kind));

/** Opens the latest report at one line, its explanation unfolded. Behind a story card it waits for the card, as Turn report does.
 *  Asked again, the new `{ line }` brings the line back after the player hid its category or scrolled away. */
export function openReportAt(line: ReportLine): void {
  const { report, seat, set } = useGame.getState();
  if (!report) return;
  feel.select();
  set({ reportOpen: true, reportTurn: null, reportArrow: null, reportFocus: { line }, heldReportRequest: { report, seat } });
}

/** Opens the deal that renews an ending lease, or null when this line is no lease or its seller can't be dealt with. */
export function renewLeaseDeal(view: PlayerView, line: ReportLine): (() => void) | null {
  const lease = line.renewLease;
  const team = lease && view.diplomacy?.deals ? view.players.find((p) => p.id === lease.from && p.alive)?.team : undefined;
  if (!lease || team === undefined) return null;
  return () => useGame.getState().set({
    diplomacyOpen: false,
    reportOpen: false,
    techOpen: false,
    diplomacyTakeover: { mode: 'deal', team, kind: 'Trade', resources: [{ resource: lease.resource, amount: -lease.amount }] },
  });
}

/** What a click on the named news does: the deal to renew, or the report at its explanation. */
export function actOnUrgent(view: PlayerView, line: ReportLine): void {
  const renew = renewLeaseDeal(view, line);
  if (renew) { feel.select(); renew(); } else openReportAt(line);
}
