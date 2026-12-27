// The sidebar's missions: what is under way with its progress, what begins this turn, and one quiet line when a mission
// can be begun. It is never a decision End turn waits for.
import { goalRow } from '../goalActionModel';
import { GoalActionRow } from '../ui/GoalActions';
import { feel } from '../feel';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { cityOf, missionSummary, type MissionNode } from './model';
import { DeedPips } from './parts';
import { openMissions } from './state';

export const readyLine = (n: number): string => (n === 1 ? '1 mission can begin' : `${n} missions can begin`);

export function MissionRow({ view, node }: { view: PlayerView; node: MissionNode }) {
  const to = node.order?.city != null ? view.cities.find((c) => c.id === node.order!.city)?.name : null;
  const place = node.order ? (node.order.city === null ? 'Stopping' : `${node.state === 'active' ? 'Moving to' : 'Beginning in'} ${to}`) : `${node.done} of ${node.view?.deeds?.length ?? node.text.deeds.length} · ${cityOf(view, node.view) ?? ''}`;
  return <button type="button" className="ms-side-row" data-testid={`side-mission-${node.chapter}-${node.route}`} onClick={() => { openMissions({ slot: { chapter: node.chapter, route: node.route } }); feel.select(); }}>
    <span className="ms-side-name"><b>{node.text.name}</b><i>{node.text.vp} VP</i></span>
    <small>{place}</small>
    {!node.order && <DeedPips node={node} />}
  </button>;
}

export function SidebarMissions({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  if (view.finished || readOnly) return null;
  const { active, beginning, ready } = missionSummary(view, orders);
  const rows = [...beginning, ...active];
  return <section className="ms-side hud-card" aria-label="Missions" data-testid="sidebar-missions" data-advisor-target="missions">
    <header><h3>Missions</h3><button type="button" className="link" onClick={() => { openMissions(); feel.select(); }} data-testid="open-missions">See all</button></header>
    {rows.map((n) => <MissionRow key={`${n.chapter}-${n.route}`} view={view} node={n} />)}
    {ready.length > 0 && <button type="button" className="ms-side-ready" data-testid="mission-ready" onClick={() => { const n = ready[0]!; openMissions({ slot: { chapter: n.chapter, route: n.route } }); feel.select(); }}>{readyLine(ready.length)}<span aria-hidden="true">›</span></button>}
    {!rows.length && !ready.length && <p>None under way.</p>}
    {/* The people's own act (the old faction goal's), while a mission under way asks for it. */}
    {goalRow(view, orders) && <div className="sidebar-goal sidebar-goal-action goal-chip"><GoalActionRow /></div>}
  </section>;
}
