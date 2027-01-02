// The sidebar's missions: what is under way with its progress, and one quiet line when a mission can be begun; before the
// first Age of missions, how to win. It is never a decision End turn waits for.
import { acceptedOrders } from '../orders';
import { goalRow } from '../goalActionModel';
import { GoalActionRow } from '../ui/GoalActions';
import { feel } from '../feel';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerView } from '../types';
import { cancelMission } from './actions';
import { chooseWonder } from './MissionCard';
import { beforeMissions, cityOf, deedsLeft, missionsOpen, missionSummary, readyLine, refusedLine, wonderToChoose, type MissionNode } from './model';
import { DeedPips } from './parts';
import { openMissions } from './state';

function MissionRow({ view, node, orders, live }: { view: PlayerView; node: MissionNode; orders: readonly Order[]; live: readonly Order[] }) {
  // Until the player starts its world wonder the city goes on with its own builds, so the row asks, and takes you there.
  const wonder = wonderToChoose(view, node, orders, live) === 'now', city = cityOf(view, node.view) ?? '';
  const left = deedsLeft(node, true);
  const place = wonder ? `Start the wonder · ${city}` : `${node.done} of ${node.view?.deeds?.length ?? node.text.deeds.length} · ${city}`;
  return <button type="button" className={`ms-side-row${wonder ? ' wonder' : ''}`} data-testid={`side-mission-${node.chapter}-${node.route}`} title={left ? `Still to do: ${left}` : undefined} onClick={() => { if (wonder) chooseWonder(view, node); else { openMissions({ slot: { chapter: node.chapter, route: node.route } }); feel.select(); } }}>
    <span className="ms-side-name"><b>{node.text.name}</b><i>{node.text.vp} VP</i></span>
    <small>{place}</small>
    <DeedPips node={node} />
  </button>;
}

/** An order for a mission that the game refused: what it was, why, and Cancel. It shows no progress and asks for nothing. */
export function RefusedMission({ view, node }: { view: PlayerView; node: MissionNode }) {
  return <div className="ms-side-refused" data-testid={`side-mission-refused-${node.chapter}-${node.route}`}>
    <button type="button" className="ms-side-row" onClick={() => { openMissions({ slot: { chapter: node.chapter, route: node.route } }); feel.select(); }}>
      <span className="ms-side-name"><b>{node.text.name}</b></span>
      <small role="alert">{refusedLine(view, node)}</small>
    </button>
    <button type="button" className="btn quiet" aria-label={`Cancel the order for “${node.text.name}”`} onClick={() => cancelMission(node)}>Cancel</button>
  </div>;
}

export function SidebarMissions({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]);
  const readOnly = useGame(isReadOnlyObserver);
  if (view.finished || readOnly) return null;
  if (!missionsOpen(view)) return <section className="ms-side hud-card" aria-label="Missions" data-testid="sidebar-missions" data-advisor-target="missions">
    <h3>Missions</h3><p>{beforeMissions(view)}</p>
  </section>;
  const live = errors?.length ? acceptedOrders(orders, errors) : orders;
  const { active, ready, refused } = missionSummary(view, orders, live);
  return <section className="ms-side hud-card" aria-label="Missions" data-testid="sidebar-missions" data-advisor-target="missions">
    <header><h3>Missions</h3><button type="button" className="link" onClick={() => { openMissions(); feel.select(); }} data-testid="open-missions">See all</button></header>
    {refused.map((n) => <RefusedMission key={`refused-${n.chapter}-${n.route}`} view={view} node={n} />)}
    {active.map((n) => <MissionRow key={`${n.chapter}-${n.route}`} view={view} node={n} orders={orders} live={live} />)}
    {ready.length > 0 && <button type="button" className="ms-side-ready" data-testid="mission-ready" onClick={() => { const n = ready[0]!; openMissions({ slot: { chapter: n.chapter, route: n.route } }); feel.select(); }}>{readyLine(ready.length)}<span aria-hidden="true">›</span></button>}
    {!active.length && !ready.length && !refused.length && <p>None under way.</p>}
    {/* The people's own act (the old faction goal's), while a mission under way asks for it. */}
    {goalRow(view, orders) && <div className="sidebar-goal sidebar-goal-action goal-chip"><GoalActionRow /></div>}
  </section>;
}
