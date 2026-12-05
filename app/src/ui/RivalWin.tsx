import { useGame } from '../store';
import { queueDiplomacy } from '../diplomacy';
import { empireTitle, headNameIfMet } from '../empires';
import { atWarLine, coalitionLine, rivalLine, type CoalitionTarget as Coalition, type RivalWin as Rival } from '../rivalWin';
import { Icon } from './bits';
import { Amounts } from './Amounts';
import type { PlayerView } from '../types';

/** Opens the Declare War dialog for `team` (the same confirmation as an attack on its city), with no attack attached. */
export function openDeclareWar(view: PlayerView, team: number) {
  const s = useGame.getState();
  s.set({ warPrompt: { seat: s.seat, view, unit: null, target: null, team } });
}

/** The plain facts and the actions against a team close to winning: who it is, who fights it, and what you may do about it. */
export function RivalWin({ view, rival, declare = true, showSummary = true }: { view: PlayerView; rival: Rival; declare?: boolean; showSummary?: boolean }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const set = useGame((s) => s.set);
  const editOrders = useGame((s) => s.editOrders);
  const at = atWarLine(view, rival);
  const people = headNameIfMet(view, rival.team);
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  return <div className="rival-win" data-testid="rival-win">
    {showSummary && <p className="rival-win-line">{rivalLine(view, rival)}</p>}
    {at && <p className="rival-win-line muted">{at}</p>}
    {blocked && <p className="rival-win-line muted" data-testid="rival-declare-blocked">You cannot declare war on {people} now: <Amounts text={blocked} /></p>}
    <div className="rival-win-actions">
      {declare && rival.declare && 'action' in rival.declare && <button className="btn primary" onClick={() => openDeclareWar(view, rival.team)}>Declare war on {people}</button>}
      {rival.offers.map(({ team, action }) => {
        const queued = orders.some((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance');
        const cost = [action.cost > 0 ? `${action.cost} Gold now` : '', (action.upkeep ?? 0) > 0 ? `${action.upkeep} Gold a turn upkeep` : ''].filter(Boolean).join(', ');
        return <span key={team} className="rival-offer">
          <button className="btn" disabled={queued || view.finished} onClick={() => editOrders((o) => queueDiplomacy(o, action.order, view))}>
            {queued ? `Alliance offered to ${empireTitle(view, team)}` : `Offer Alliance to ${empireTitle(view, team)}`}
          </button>
          {cost && <small className="rival-cost">Costs {cost}</small>}
        </span>;
      })}
      <button className="link" onClick={() => set({ vpExpanded: true })}>Score ledger</button>
    </div>
  </div>;
}

/** Opens the Declare War dialog for `team` with Alliance offers to `allies` queued alongside: joining the coalition against it. */
export function openJoinCoalition(view: PlayerView, team: number, allies: number[]) {
  const s = useGame.getState();
  s.set({ warPrompt: { seat: s.seat, view, unit: null, target: null, team, allies } });
}

/**
 * The strip under a runaway leader's row in the Victory race: how far ahead it is, who already fights it, and one primary
 * action. With enemies you may ally with, "Join the coalition" declares War and offers each of them an Alliance in one
 * confirmation; with none, it is a plain declaration. Already at War with it, the strip offers the Alliances alone.
 */
export function CoalitionStrip({ view, rival }: { view: PlayerView; rival: Coalition }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const editOrders = useGame((s) => s.editOrders);
  const people = headNameIfMet(view, rival.team);
  const at = atWarLine(view, rival);
  const canDeclare = !!rival.declare && 'action' in rival.declare;
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  const allies = rival.offers.map((o) => o.team);
  const costOf = (action: Rival['offers'][number]['action']) => [action.cost > 0 ? `${action.cost} Gold now` : '', (action.upkeep ?? 0) > 0 ? `${action.upkeep} Gold a turn upkeep` : ''].filter(Boolean).join(', ');
  return <div className="rv-coalition" data-testid="coalition-strip" role="group" aria-label={`Against ${people}`}>
    <p className="rv-coalition-line"><Icon name="ui-alert" size={13} />{coalitionLine(view, rival)}</p>
    <p className="rv-coalition-line muted">{at ?? 'Nobody is at war with them yet.'}</p>
    {blocked && !view.finished && <p className="rv-coalition-line muted" data-testid="rival-declare-blocked">You cannot declare war on {people} now: <Amounts text={blocked} /></p>}
    {!view.finished && <div className="rv-coalition-actions">
      {canDeclare && <button className="btn" data-testid="join-coalition" title={allies.length ? `Declare war on ${people} and offer an Alliance to ${allies.map((t) => empireTitle(view, t)).join(', ')}` : undefined} onClick={() => (allies.length ? openJoinCoalition(view, rival.team, allies) : openDeclareWar(view, rival.team))}>
        {allies.length ? 'Join the coalition' : `Declare war on ${people}`}
      </button>}
      {!canDeclare && rival.offers.map(({ team, action }) => {
        const queued = orders.some((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance');
        const cost = costOf(action);
        return <span key={team} className="rival-offer">
          <button className="btn" onClick={() => editOrders((o) => queueDiplomacy(o, action.order, view))} disabled={queued}>
            {queued ? `Alliance offered to ${empireTitle(view, team)}` : `Offer Alliance to ${empireTitle(view, team)}`}
          </button>
          {cost && <small className="rival-cost">Costs {cost}</small>}
        </span>;
      })}
    </div>}
  </div>;
}
