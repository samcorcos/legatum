import { empireTitle, isTeamAlive } from './empires';
import { withThe } from './resources';
import type { DiplomaticAction, PeaceProposal, PlayerView, TeamId } from './types';

/** Historical War relations can outlive either empire. */
export function continuingWars(view: PlayerView, from: TeamId, to: TeamId) {
  return (view.diplomacy?.relations ?? []).filter((r) => r.state === 'War'
    && (r.a === from || r.a === to) !== (r.b === from || r.b === to)
    && isTeamAlive(view, r.a) && isTeamAlive(view, r.b));
}

/** A Peace binds its two named teams; other wars continue, including wars with either ally. */
export function peaceScope(view: PlayerView, p: Pick<PeaceProposal, 'from' | 'to' | 'required_teams'>) {
  const other = p.from === view.team ? p.to : p.from;
  const called = (team: TeamId) => withThe(empireTitle(view, team));
  const name = called(other);
  const subject = `Peace with ${name}`;
  const title = `${subject}: ends only your war with ${name}`;
  const wars = continuingWars(view, p.from, p.to);
  const reason = wars.map((r) => {
    const owner: TeamId = r.a === view.team || r.b === view.team ? view.team
      : r.a === p.from || r.a === p.to ? r.a : r.b;
    const enemy = r.a === owner ? r.b : r.a;
    return owner === view.team ? `Your war with ${called(enemy)} continues.`
      : `The war between ${called(owner)} and ${called(enemy)} continues.`;
  }).join(' ');
  return { subject, title, ending: 'ends that war', reason };
}

export function peaceScopeForAction(view: PlayerView, action: DiplomaticAction) {
  const order = action.order;
  if (order.type !== 'ProposeTreaty' || order.kind !== 'Peace') return null;
  return peaceScope(view, { from: view.team, to: order.to });
}
