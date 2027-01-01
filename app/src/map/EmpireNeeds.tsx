import { needRows } from '../empireOverview';
import { lastCitiesOccupied } from '../limitedWars';
import { useGame } from '../store';
import type { PendingDecision } from '../turnFlow';
import type { PlayerView } from '../types';
import { Icon } from '../ui/bits';
import { useCityAlarms } from '../ui/useCityAlarms';
import { useDecisions } from './useDecisions';

/** What Return and the turn button go through, with a row for each. `only`: one section's part of it, and nothing at all when that is empty. `bare`: without the heading. */
export function Needs({ view, only, bare }: { view: PlayerView; only?: (d: PendingDecision) => boolean; bare?: boolean }) {
  const all = useDecisions(view), list = only ? all.filter(only) : all, selection = useGame((s) => s.selection);
  const held = useGame((s) => !!s.busy || !!s.ready[s.seat]);
  // A city under attack, or your last one occupied, has its own card above, with the way there.
  const rows = needRows(view, list.filter((d) => d.kind !== 'siege'), selection), alarms = useCityAlarms().length > 0 || lastCitiesOccupied(view).length > 0;
  if (view.finished || (!rows.length && (only || list.length))) return null;
  return <section className="ep-needs" aria-label="Needs you this turn">
    {!bare && <h3>{rows.length ? 'Needs you this turn' : <><Icon name="ui-check" size={15} className="ui-mark" /> {alarms ? 'Nothing else needs you this turn' : 'Nothing needs you this turn'}</>}</h3>}
    {rows.length > 0 && <ul>{rows.map((r) => <li key={r.key} className={r.spare ? 'spare' : undefined}>
      <button type="button" disabled={held} onClick={() => useGame.getState().openDecision(r.decision)}>
        <span><b>{r.title}</b>{r.detail && <small>{r.detail}{r.place && <> <span>{r.place}</span></>}</small>}</span><i aria-hidden="true">›</i>
      </button>
    </li>)}</ul>}
  </section>;
}
